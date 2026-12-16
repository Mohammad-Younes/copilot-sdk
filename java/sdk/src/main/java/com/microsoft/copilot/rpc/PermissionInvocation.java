/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

package com.microsoft.copilot.rpc;

import com.microsoft.copilot.CopilotExperimental;
import com.microsoft.copilot.generated.AssistedApprovalAssessment;
import com.microsoft.copilot.generated.PermissionApprovalPolicy;

/**
 * Context information for a permission request invocation.
 * <p>
 * This object provides context about the session where the permission request
 * originated.
 *
 * @see PermissionHandler
 * @since 1.0.0
 */
public final class PermissionInvocation {

    private String sessionId;
    private String requestId;
    private boolean managedSettingsEnabled;
    private PermissionApprovalPolicy approvalPolicy;
    private AssistedApprovalAssessment assistedApprovalAssessment;
    private String commandSummary;
    private PermissionRequest promptRequest;
    private String programToolCallId;

    /**
     * Gets the program invocation owning this permission request.
     *
     * @return the owning program tool call ID, or {@code null} for ordinary
     *         requests
     */
    public String getProgramToolCallId() {
        return programToolCallId;
    }

    /**
     * Sets the program invocation owning this permission request.
     *
     * @param programToolCallId
     *            the owning program tool call ID, or {@code null}
     * @return this invocation for method chaining
     */
    public PermissionInvocation setProgramToolCallId(String programToolCallId) {
        this.programToolCallId = programToolCallId;
        return this;
    }

    /**
     * Gets the session ID where the permission was requested.
     *
     * @return the session ID
     */
    public String getSessionId() {
        return sessionId;
    }

    /**
     * Sets the session ID.
     *
     * @param sessionId
     *            the session ID
     * @return this invocation for method chaining
     */
    public PermissionInvocation setSessionId(String sessionId) {
        this.sessionId = sessionId;
        return this;
    }

    /**
     * Gets the identifier of the pending request that the handler will answer.
     *
     * @return the pending request ID, or {@code null} for legacy direct callbacks
     */
    public String getRequestId() {
        return requestId;
    }

    /**
     * Sets the identifier of the pending request that the handler will answer.
     *
     * @param requestId
     *            the pending request ID
     * @return this invocation for method chaining
     */
    public PermissionInvocation setRequestId(String requestId) {
        this.requestId = requestId;
        return this;
    }

    /**
     * Gets whether managed settings are enabled for this session.
     *
     * @return whether managed settings are enabled
     */
    public boolean isManagedSettingsEnabled() {
        return managedSettingsEnabled;
    }

    /**
     * Sets whether managed settings are enabled for this session.
     *
     * @param managedSettingsEnabled
     *            whether managed settings are enabled
     * @return this invocation for method chaining
     */
    public PermissionInvocation setManagedSettingsEnabled(boolean managedSettingsEnabled) {
        this.managedSettingsEnabled = managedSettingsEnabled;
        return this;
    }

    /**
     * Gets the effective runtime-computed approval policy (or a fail-closed
     * fallback synthesized by the SDK for older runtimes).
     *
     * @return the approval policy, or {@code null} if unset
     */
    public PermissionApprovalPolicy getApprovalPolicy() {
        return approvalPolicy;
    }

    /**
     * Sets the effective approval policy.
     *
     * @param approvalPolicy
     *            the approval policy, or {@code null}
     * @return this invocation for method chaining
     */
    public PermissionInvocation setApprovalPolicy(PermissionApprovalPolicy approvalPolicy) {
        this.approvalPolicy = approvalPolicy;
        return this;
    }

    /**
     * Reports whether the host may approve this request using its own non-human
     * policy without asking a human. Returns {@code false} (fail-closed) when
     * {@link #getApprovalPolicy()} is {@code null}.
     *
     * @return {@code true} if host auto-approval is permitted
     */
    public boolean isHostAutoApprovalAllowed() {
        return approvalPolicy != null && Boolean.TRUE.equals(approvalPolicy.hostAutoApprovalAllowed());
    }

    /**
     * Reports whether the host may approve this request by returning
     * {@link PermissionRequestResult#acceptAssistedApproval()} without asking a
     * human. Returns {@code false} (fail-closed) when {@link #getApprovalPolicy()}
     * is {@code null}.
     *
     * @return {@code true} if accepting the Assisted Permissions recommendation is
     *         permitted
     */
    public boolean canAcceptAssistedApproval() {
        return approvalPolicy != null && Boolean.TRUE.equals(approvalPolicy.canAcceptAssistedApproval());
    }

    /**
     * Reports whether a human decision is required
     * ({@code !isHostAutoApprovalAllowed() && !canAcceptAssistedApproval()}).
     * Returns {@code true} (fail-closed) when {@link #getApprovalPolicy()} is
     * {@code null}.
     *
     * @return {@code true} if a human decision is required
     */
    public boolean requiresHumanApproval() {
        return !isHostAutoApprovalAllowed() && !canAcceptAssistedApproval();
    }

    /**
     * Gets the canonical runtime-owned Assisted Permissions assessment.
     * <p>
     * This explains the assisted review only; {@code permission.completed} remains
     * authoritative for the final permission result. It is {@code null} with older
     * runtimes and legacy direct permission callbacks.
     *
     * @return the assisted approval assessment, or {@code null} when unavailable
     */
    @CopilotExperimental
    public AssistedApprovalAssessment getAssistedApprovalAssessment() {
        return assistedApprovalAssessment;
    }

    /**
     * Sets the canonical runtime-owned Assisted Permissions assessment.
     *
     * @param assistedApprovalAssessment
     *            the assessment, or {@code null}
     * @return this invocation for method chaining
     */
    @CopilotExperimental
    public PermissionInvocation setAssistedApprovalAssessment(AssistedApprovalAssessment assistedApprovalAssessment) {
        this.assistedApprovalAssessment = assistedApprovalAssessment;
        return this;
    }

    /**
     * Gets the runtime-generated plain-language summary of detected shell command
     * effects for interactive prompts.
     * <p>
     * Display-only and heuristic: may be incomplete and is not a safety verdict or
     * part of approval identity.
     *
     * @return the command summary, or {@code null} when unavailable
     */
    @CopilotExperimental
    public String getCommandSummary() {
        return commandSummary;
    }

    /**
     * Sets the runtime-generated plain-language summary of detected shell command
     * effects.
     *
     * @param commandSummary
     *            the command summary, or {@code null}
     * @return this invocation for method chaining
     */
    @CopilotExperimental
    public PermissionInvocation setCommandSummary(String commandSummary) {
        this.commandSummary = commandSummary;
        return this;
    }

    /**
     * Gets the derived user-facing permission prompt supplied by newer runtimes.
     * <p>
     * Prefer {@link #requiresHumanApproval()},
     * {@link #canAcceptAssistedApproval()}, and
     * {@link #isHostAutoApprovalAllowed()} to decide how a request may be settled.
     * Prompt-only fields are available through
     * {@link PermissionRequest#getExtensionData()}; use
     * {@link UrlPermissionPrompt#from(PermissionRequest)} to read {@code url}
     * prompt fields with their types.
     *
     * @return the derived prompt, or {@code null} when unavailable
     */
    public PermissionRequest getPromptRequest() {
        return promptRequest;
    }

    /**
     * Sets the derived user-facing permission prompt.
     *
     * @param promptRequest
     *            the derived prompt, or {@code null}
     * @return this invocation for method chaining
     */
    public PermissionInvocation setPromptRequest(PermissionRequest promptRequest) {
        this.promptRequest = promptRequest;
        return this;
    }
}
