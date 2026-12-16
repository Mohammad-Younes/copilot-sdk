/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

package com.microsoft.copilot;

import java.util.Objects;

import com.fasterxml.jackson.databind.JsonNode;
import com.microsoft.copilot.generated.rpc.DecisionErrorData;
import com.microsoft.copilot.generated.rpc.DecisionErrorKind;

/**
 * Reports that a {@link CopilotDecisions#ask} request failed. Branch on
 * {@link #getKind()} to decide how to respond.
 * <p>
 * The runtime's JSON-RPC error is available as the {@linkplain #getCause()
 * cause}. Calls to {@link java.util.concurrent.CompletableFuture#get()} wrap
 * this exception in an {@link java.util.concurrent.ExecutionException}; calls
 * to {@link java.util.concurrent.CompletableFuture#join()} wrap it in a
 * {@link java.util.concurrent.CompletionException}.
 */
@CopilotExperimental
public final class DecisionException extends RuntimeException {

    private static final long serialVersionUID = 1L;

    private final transient DecisionErrorData data;

    /**
     * Creates the exception for a rejected decision request.
     *
     * @param message
     *            the error message from the runtime
     * @param data
     *            the runtime's error data
     * @param cause
     *            the underlying JSON-RPC error, or {@code null}
     * @throws NullPointerException
     *             if {@code data} is {@code null}
     */
    public DecisionException(String message, DecisionErrorData data, Throwable cause) {
        super(message, cause);
        this.data = Objects.requireNonNull(data, "data");
    }

    /**
     * Returns the error category to branch on.
     *
     * @return the error kind, or {@code null} after deserialization
     */
    public DecisionErrorKind getKind() {
        return data == null ? null : data.kind();
    }

    /**
     * Returns the runtime's full error data, including violations, status code and
     * retry delay.
     *
     * @return the error data, or {@code null} after deserialization
     */
    public DecisionErrorData getData() {
        return data;
    }

    /**
     * Converts a {@code decisions.ask} JSON-RPC error carrying
     * {@link DecisionErrorData} into a {@link DecisionException}.
     *
     * @return the converted exception, or {@code null} if {@code error} does not
     *         carry decision error data
     */
    static DecisionException from(Throwable error) {
        if (!(error instanceof JsonRpcException rpcError)) {
            return null;
        }
        JsonNode node = rpcError.getData();
        if (node == null || !node.isObject() || !node.path("kind").isTextual()) {
            return null;
        }
        DecisionErrorData data;
        try {
            data = JsonRpcClient.getObjectMapper().convertValue(node, DecisionErrorData.class);
        } catch (IllegalArgumentException e) {
            return null;
        }
        return new DecisionException(rpcError.getMessage(), data, rpcError);
    }
}
