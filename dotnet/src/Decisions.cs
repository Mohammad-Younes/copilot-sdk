/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

using Microsoft.Copilot.Rpc;
using System.Diagnostics.CodeAnalysis;
using System.Text.Json;

namespace Microsoft.Copilot;

/// <summary>
/// Asks decision models questions about shared context. Access it through <see cref="CopilotClient.Decisions"/>.
/// </summary>
/// <remarks>
/// Decision models answer yes/no, pick-one, and rating questions; they cannot run a chat session.
/// Use <see cref="CopilotClient.ListDecisionModelsAsync"/> to list them.
/// </remarks>
[Experimental(Diagnostics.Experimental)]
public sealed class CopilotDecisions
{
    private readonly Func<CancellationToken, Task<ServerRpc>> _getServerRpc;

    internal CopilotDecisions(Func<CancellationToken, Task<ServerRpc>> getServerRpc)
    {
        _getServerRpc = getServerRpc;
    }

    /// <summary>
    /// Asks a decision model questions about shared context and returns normalized probabilities.
    /// </summary>
    /// <param name="context">Shared context every question sees. The runtime never truncates it; an oversized request fails with <see cref="DecisionErrorKind.TooLarge"/>.</param>
    /// <param name="questions">Questions to answer about the context. Names must be unique; answers come back in the same order.</param>
    /// <param name="selectionId">Opaque account identifier returned by <c>account.getAllUsers</c>. When omitted, the current account is used.</param>
    /// <param name="gitHubToken">GitHub token to ask as. When provided, it is used instead of the current account or <paramref name="selectionId"/>.</param>
    /// <param name="model">Decision model ID from <see cref="CopilotClient.ListDecisionModelsAsync"/>. When omitted, the runtime uses its default decision model for the account.</param>
    /// <param name="timeoutMs">End-to-end deadline in milliseconds. Defaults to 5000; allowed range 250-30000.</param>
    /// <param name="purpose">Static identifier of the calling feature, used only for telemetry and never sent to the model, for example <c>vscode.chat.route</c>.</param>
    /// <param name="cancellationToken">A <see cref="CancellationToken"/> that can be used to cancel the operation.</param>
    /// <returns>A task that resolves with the decision model's answers.</returns>
    /// <remarks>Starts the client if needed.</remarks>
    /// <exception cref="DecisionException">Thrown when the runtime rejects the request with <see cref="DecisionErrorData"/>.</exception>
    /// <exception cref="RemoteRpcException">Thrown for other JSON-RPC errors.</exception>
    public async Task<DecisionsAskResult> AskAsync(
        DecisionContext context,
        IList<DecisionQuestion> questions,
        string? selectionId = null,
        string? gitHubToken = null,
        string? model = null,
        int? timeoutMs = null,
        string? purpose = null,
        CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(context);
        ArgumentNullException.ThrowIfNull(questions);

        var server = await _getServerRpc(cancellationToken).ConfigureAwait(false);
        try
        {
            return await server.Decisions.AskAsync(
                context, questions, selectionId, gitHubToken, model, timeoutMs, purpose, cancellationToken).ConfigureAwait(false);
        }
        catch (RemoteRpcException error) when (DecisionException.FromRemoteError(error) is { } decisionError)
        {
            throw decisionError;
        }
    }
}

/// <summary>
/// The exception thrown when a decision request fails with <see cref="DecisionErrorData"/>.
/// </summary>
/// <remarks>
/// Branch on <see cref="Kind"/>. The originating <see cref="RemoteRpcException"/>, when there is one,
/// is the <see cref="Exception.InnerException"/>.
/// </remarks>
[Experimental(Diagnostics.Experimental)]
public sealed class DecisionException : Exception
{
    /// <summary>Initializes a new instance of the <see cref="DecisionException"/> class.</summary>
    /// <param name="message">The error message.</param>
    /// <param name="errorData">The structured decision error.</param>
    /// <param name="innerException">The exception that caused this error, if any.</param>
    public DecisionException(string message, DecisionErrorData errorData, Exception? innerException = null)
        : base(message, innerException)
    {
        ArgumentNullException.ThrowIfNull(errorData);
        ErrorData = errorData;
    }

    /// <summary>Gets the error category to branch on.</summary>
    public DecisionErrorKind Kind => ErrorData.Kind;

    /// <summary>Gets the full structured error, including violations, status code, and retry delay.</summary>
    public DecisionErrorData ErrorData { get; }

    internal static DecisionException? FromRemoteError(RemoteRpcException error)
    {
        if (error.ErrorData is not { ValueKind: JsonValueKind.Object } data
            || !data.TryGetProperty("kind", out var kind)
            || kind.ValueKind != JsonValueKind.String)
        {
            return null;
        }

        DecisionErrorData? errorData;
        try
        {
            errorData = data.Deserialize(RpcJsonContext.Default.DecisionErrorData);
        }
        catch (JsonException)
        {
            return null;
        }

        return errorData is null ? null : new DecisionException(error.Message, errorData, error);
    }
}
