/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

using Microsoft.Copilot.Rpc;

namespace Microsoft.Copilot;

/// <summary>Provides pre-built permission request handlers.</summary>
public static class PermissionHandler
{
    /// <summary>
    /// A permission handler that approves requests when managed settings are disabled.
    /// </summary>
    public static Func<PermissionRequest, PermissionInvocation, Task<PermissionDecision>> ApproveAll { get; } =
        (request, invocation) => invocation.ManagedSettingsEnabled
            ? Task.FromException<PermissionDecision>(
                new InvalidOperationException("ApproveAll cannot be used when managed settings are enabled"))
            : RequiresManagedApproval(request)
                ? Task.FromResult(PermissionDecision.NoResult())
                : Task.FromResult(PermissionDecision.ApproveOnce());

    private static bool RequiresManagedApproval(PermissionRequest request)
    {
        if (request.ManagedApprovalRequired is true)
        {
            return true;
        }

        // Only reached for a request that did not deserialize into a generated
        // variant. Keep this list in sync with the PermissionRequest discriminators
        // so a known kind is never treated as requiring managed approval.
        return request.GetType() == typeof(PermissionRequest)
            && request.Kind is not ("shell"
                or "write"
                or "read"
                or "mcp"
                or "url"
                or "memory"
                or "custom-tool"
                or "hook"
                or "extension-management"
                or "workflow"
                or "extension-launch"
                or "extension-env-access");
    }

    internal static PermissionApprovalPolicy ResolveApprovalPolicy(
        PermissionRequest request,
        PermissionPromptRequest? promptRequest = null,
        PermissionApprovalPolicy? approvalPolicy = null)
    {
        if (approvalPolicy is not null)
        {
            return new PermissionApprovalPolicy
            {
                HostAutoApprovalAllowed = approvalPolicy.HostAutoApprovalAllowed,
                CanAcceptAssistedApproval = approvalPolicy.CanAcceptAssistedApproval,
            };
        }

        if (request is null)
        {
            return new PermissionApprovalPolicy
            {
                HostAutoApprovalAllowed = false,
                CanAcceptAssistedApproval = false,
            };
        }

        var rawManaged = RequiresManagedApproval(request);
        var sandboxBypass = request switch
        {
            PermissionRequestShell s => s.RequestSandboxBypass is true,
            PermissionRequestRead r => r.RequestSandboxBypass is true,
            PermissionRequestWrite w => w.RequestSandboxBypass is true,
            PermissionRequestUrl u => u.RequestSandboxBypass is true,
            _ => false,
        };

        var promptManaged = promptRequest switch
        {
            PermissionPromptRequestCommands c => c.ManagedApprovalRequired is true,
            PermissionPromptRequestRead r => r.ManagedApprovalRequired is true,
            PermissionPromptRequestWrite w => w.ManagedApprovalRequired is true,
            PermissionPromptRequestUrl u => u.ManagedApprovalRequired is true,
            PermissionPromptRequestWorkflow wf => wf.ManagedApprovalRequired is true,
            not null when promptRequest.GetType() == typeof(PermissionPromptRequest) => true,
            _ => false,
        };
        sandboxBypass = sandboxBypass || promptRequest switch
        {
            PermissionPromptRequestCommands c => c.RequestSandboxBypass is true,
            PermissionPromptRequestUrl u => u.RequestSandboxBypass is true,
            _ => false,
        };
        var managed = rawManaged || promptManaged;
        return new PermissionApprovalPolicy
        {
            HostAutoApprovalAllowed = !managed && !sandboxBypass,
            CanAcceptAssistedApproval = false,
        };
    }
}
