/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

using System.Reflection;
using System.Text.Json;
using System.Text.Json.Serialization.Metadata;
using Microsoft.Copilot.Rpc;
using Xunit;

namespace Microsoft.Copilot.Test.Unit;

public class PermissionHandlerTests
{
    private static readonly JsonSerializerOptions SerializerOptions = new()
    {
        TypeInfoResolver = new DefaultJsonTypeInfoResolver(),
    };

    [Fact]
    public void PermissionEventExposesManagedApprovalRequired()
    {
        const string json = """
            {
              "permissionRequest": {
                "kind": "read",
                "intention": "Read managed content",
                "path": "/workspace/file.txt",
                "managedApprovalRequired": true
              },
              "requestId": "permission-1"
            }
            """;

        var data = JsonSerializer.Deserialize<PermissionRequestedData>(
            json,
            SerializerOptions);

        Assert.NotNull(data);
        var request = Assert.IsType<PermissionRequestRead>(data.PermissionRequest);
        Assert.True(request.ManagedApprovalRequired);
        PermissionRequest genericRequest = request;
        Assert.True(genericRequest.ManagedApprovalRequired);
    }

    [Fact]
    public async Task ApproveAllThrowsWhenManagedSettingsEnabled()
    {
        var request = new PermissionRequest
        {
            Kind = "read",
            ManagedApprovalRequired = true,
        };

        await Assert.ThrowsAsync<InvalidOperationException>(() =>
            PermissionHandler.ApproveAll(request, new PermissionInvocation
            {
                ManagedSettingsEnabled = true,
            }));
    }

    [Fact]
    public async Task ApproveAllApprovesOrdinaryRequest()
    {
        var request = new PermissionRequest { Kind = "read" };

        var decision = await PermissionHandler.ApproveAll(request, new PermissionInvocation());

        Assert.IsType<PermissionDecisionApproveOnce>(decision);
    }

    [Fact]
    public async Task ApproveAllLeavesManagedRequestPendingWhenSessionFlagIsAbsent()
    {
        var request = new PermissionRequestRead
        {
            Intention = "Read managed content",
            ManagedApprovalRequired = true,
            Path = "/workspace/file.txt",
        };

        var decision = await PermissionHandler.ApproveAll(request, new PermissionInvocation());

        Assert.IsType<PermissionDecisionNoResult>(decision);
    }

    [Fact]
    public async Task ApproveAllLeavesUnknownRequestPending()
    {
        var request = new PermissionRequest { Kind = "future-managed-kind" };

        var decision = await PermissionHandler.ApproveAll(request, new PermissionInvocation());

        Assert.IsType<PermissionDecisionNoResult>(decision);
    }

    [Fact]
    public void AcceptAssistedApprovalReturnsAttributedApproveOnce()
    {
#pragma warning disable MCPSDK001
        var decision = PermissionDecision.AcceptAssistedApproval();
        Assert.IsType<PermissionDecisionApproveOnce>(decision);
        Assert.NotNull(decision.DecisionContext);
        Assert.Equal(PermissionDecisionSource.AssistedApproval, decision.DecisionContext.Source);
        Assert.Null(decision.DecisionContext.ResponseCapability);
        Assert.Equal(PermissionDecisionSurface.Sdk, decision.DecisionContext.Surface);
        Assert.Equal(PermissionDecisionOutcome.AutoApproved, decision.DecisionContext.Outcome);
#pragma warning restore MCPSDK001
    }

    [Fact]
    public void PermissionInvocationApprovalPolicyFailsClosedAndResolvesFallback()
    {
        var unset = new PermissionInvocation();
        Assert.False(unset.HostAutoApprovalAllowed);
        Assert.False(unset.CanAcceptAssistedApproval);
        Assert.True(unset.RequiresHumanApproval);

        var managedMcp = new PermissionRequestMcp
        {
            ServerName = "srv",
            ToolName = "read",
            ToolTitle = "Read",
            ReadOnly = true,
            ManagedApprovalRequired = true,
        };
        var runtimePolicy = ResolveApprovalPolicy(
            managedMcp,
            null,
            new PermissionApprovalPolicy
            {
                HostAutoApprovalAllowed = false,
                CanAcceptAssistedApproval = true,
            });
        var runtimeInv = new PermissionInvocation { ApprovalPolicy = runtimePolicy };
        Assert.False(runtimeInv.HostAutoApprovalAllowed);
        Assert.True(runtimeInv.CanAcceptAssistedApproval);
        Assert.False(runtimeInv.RequiresHumanApproval);

#pragma warning disable MCPSDK001
        var olderMcpFallback = ResolveApprovalPolicy(
            managedMcp,
            new PermissionPromptRequestMcp
            {
                ServerName = "srv",
                ToolName = "read",
                ToolTitle = "Read",
                AssistedApproval = new PermissionAssistedApproval
                {
                    Recommendation = AssistedApprovalRecommendation.Approve,
                },
            },
            null);
        Assert.False(olderMcpFallback.HostAutoApprovalAllowed);
        Assert.False(olderMcpFallback.CanAcceptAssistedApproval);

        var olderManagedFallback = ResolveApprovalPolicy(
            new PermissionRequestShell
            {
                CanOfferSessionApproval = false,
                Commands = [],
                FullCommandText = "ls",
                HasWriteFileRedirection = false,
                Intention = "List",
                PossiblePaths = [],
                PossibleUrls = [],
                ManagedApprovalRequired = true,
            },
            new PermissionPromptRequestCommands
            {
                CanOfferSessionApproval = false,
                CommandIdentifiers = ["ls"],
                FullCommandText = "ls",
                Intention = "List",
                AssistedApproval = new PermissionAssistedApproval
                {
                    Recommendation = AssistedApprovalRecommendation.Approve,
                },
            },
            null);
        Assert.False(olderManagedFallback.HostAutoApprovalAllowed);
        Assert.False(olderManagedFallback.CanAcceptAssistedApproval);

        var olderPlainFallback = ResolveApprovalPolicy(
            new PermissionRequestRead { Intention = "Read", Path = "/tmp/a" },
            null,
            null);
        Assert.True(olderPlainFallback.HostAutoApprovalAllowed);
        Assert.False(olderPlainFallback.CanAcceptAssistedApproval);
#pragma warning restore MCPSDK001
    }

    private static PermissionApprovalPolicy ResolveApprovalPolicy(
        PermissionRequest request,
        PermissionPromptRequest? promptRequest,
        PermissionApprovalPolicy? approvalPolicy)
    {
        var method = typeof(PermissionHandler).GetMethod(
            "ResolveApprovalPolicy",
            BindingFlags.Static | BindingFlags.NonPublic)
            ?? throw new InvalidOperationException("ResolveApprovalPolicy was not found.");
        return (PermissionApprovalPolicy)method.Invoke(null, [request, promptRequest, approvalPolicy])!;
    }
}
