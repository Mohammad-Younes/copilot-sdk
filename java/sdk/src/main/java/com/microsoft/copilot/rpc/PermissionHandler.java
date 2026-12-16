/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

package com.microsoft.copilot.rpc;

import java.util.concurrent.CompletableFuture;

/**
 * Functional interface for handling permission requests from the AI assistant.
 * <p>
 * When the assistant needs permission to perform certain actions (such as
 * executing tools or accessing resources), this handler is invoked to approve
 * or deny the request. Check
 * {@link PermissionInvocation#requiresHumanApproval()},
 * {@link PermissionInvocation#canAcceptAssistedApproval()}, and
 * {@link PermissionInvocation#isHostAutoApprovalAllowed()} before applying host
 * auto-approval, and return
 * {@link PermissionRequestResult#acceptAssistedApproval()} when accepting an
 * Assisted Permissions recommendation.
 *
 * <h2>Example Implementation</h2>
 *
 * <pre>{@code
 * PermissionHandler handler = (request, invocation) -> {
 * 	// Apply application-specific denials before any automatic approval.
 * 	if ("dangerous-action".equals(request.getKind())) {
 * 		return CompletableFuture.completedFuture(PermissionRequestResult.reject(null));
 * 	}
 * 	if (invocation.requiresHumanApproval()) {
 * 		return requestHumanApproval(request);
 * 	}
 * 	if (invocation.canAcceptAssistedApproval()) {
 * 		return CompletableFuture.completedFuture(PermissionRequestResult.acceptAssistedApproval());
 * 	}
 *
 * 	return CompletableFuture.completedFuture(PermissionRequestResult.approveOnce());
 * };
 * }</pre>
 * <p>
 * Event-based permission dispatch can use
 * {@link PermissionRequestResult#noResult()} to let another connected client
 * answer a pending request. Legacy protocol-v2 callbacks require a decision and
 * cannot abstain.
 *
 * <p>
 * A pre-built handler that approves all requests is available as
 * {@link #APPROVE_ALL}.
 *
 * @see SessionPermissionOptions#setOnRequest(PermissionHandler)
 * @see PermissionRequest
 * @see PermissionRequestResult
 * @since 1.0.0
 */
@FunctionalInterface
public interface PermissionHandler {

    /**
     * A pre-built handler that approves permission requests when managed settings
     * are disabled.
     *
     * @since 1.0.11
     */
    PermissionHandler APPROVE_ALL = (request, invocation) -> {
        if (invocation.isManagedSettingsEnabled()) {
            return CompletableFuture.failedFuture(
                    new IllegalStateException("APPROVE_ALL cannot be used when managed settings are enabled"));
        }
        if (Boolean.TRUE.equals(request.getManagedApprovalRequired())) {
            return CompletableFuture.completedFuture(PermissionRequestResult.noResult());
        }
        return CompletableFuture.completedFuture(PermissionRequestResult.approveOnce());
    };

    /**
     * Handles a permission request from the assistant.
     * <p>
     * The handler should evaluate the request and return a result indicating
     * whether the permission is granted or denied.
     *
     * @param request
     *            the permission request details
     * @param invocation
     *            the invocation context with session information
     * @return a future that completes with the permission decision
     */
    CompletableFuture<PermissionRequestResult> handle(PermissionRequest request, PermissionInvocation invocation);
}
