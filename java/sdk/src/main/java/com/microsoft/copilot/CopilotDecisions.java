/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

package com.microsoft.copilot;

import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;
import java.util.function.Function;

import com.microsoft.copilot.generated.rpc.DecisionsAskParams;
import com.microsoft.copilot.generated.rpc.DecisionsAskResult;

/**
 * Asks decision models questions about shared context. Obtain an instance from
 * {@link CopilotClient#getDecisions()}.
 */
@CopilotExperimental
public final class CopilotDecisions {

    private final Function<DecisionsAskParams, CompletableFuture<DecisionsAskResult>> ask;

    CopilotDecisions(Function<DecisionsAskParams, CompletableFuture<DecisionsAskResult>> ask) {
        this.ask = ask;
    }

    /**
     * Asks a decision model yes/no, pick-one, or rating questions about shared
     * context.
     * <p>
     * Decisions are sessionless, so a host can classify or route a request before
     * any session exists. Use {@link CopilotClient#listDecisionModels()} to
     * discover the {@code model} IDs. Starts the client if needed.
     *
     * @param params
     *            the context and questions to ask
     * @return a future that resolves with the answers; it completes exceptionally
     *         with a {@link DecisionException} when the runtime rejects the
     *         request, and with the original error for other failures
     */
    public CompletableFuture<DecisionsAskResult> ask(DecisionsAskParams params) {
        return ask.apply(params).exceptionallyCompose(error -> {
            Throwable cause = error instanceof CompletionException && error.getCause() != null
                    ? error.getCause()
                    : error;
            DecisionException decisionError = DecisionException.from(cause);
            return CompletableFuture.failedFuture(decisionError != null ? decisionError : error);
        });
    }
}
