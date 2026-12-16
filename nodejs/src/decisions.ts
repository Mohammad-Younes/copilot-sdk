/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

import { ResponseError } from "vscode-jsonrpc/node";
import type {
    DecisionErrorData,
    DecisionErrorKind,
    DecisionsAskRequest,
    DecisionsAskResult,
} from "./generated/rpc.js";

/**
 * Asks decision models questions about shared context.
 *
 * @experimental
 */
export interface CopilotDecisions {
    /**
     * Ask a decision model yes/no, pick-one, or rating questions about shared
     * context. Sessionless, so a host can classify or route a request before
     * any session exists. Use {@link CopilotClient.listDecisionModels} to
     * discover the `model` ids. Starts the client if needed.
     *
     * @throws {DecisionError} The runtime rejected the request; branch on
     *     {@link DecisionError.kind}.
     */
    ask(params: DecisionsAskRequest): Promise<DecisionsAskResult>;
}

/**
 * A `decisions.ask` request failed. {@link kind} says why. The underlying
 * JSON-RPC `ResponseError`, with its code, is the `cause`.
 *
 * @experimental
 */
export class DecisionError extends Error {
    /** Error category to branch on. */
    readonly kind: DecisionErrorKind;

    constructor(
        message: string,
        /** Full error data from the runtime, including violations, status code and retry delay. */
        public readonly data: DecisionErrorData,
        options?: ErrorOptions
    ) {
        super(message, options);
        this.name = "DecisionError";
        this.kind = data.kind;
    }
}

/** Converts a `decisions.ask` JSON-RPC error carrying `DecisionErrorData` into a {@link DecisionError}. */
export function toDecisionError(error: unknown): unknown {
    if (
        error instanceof ResponseError &&
        typeof error.data === "object" &&
        error.data !== null &&
        typeof (error.data as { kind?: unknown }).kind === "string"
    ) {
        return new DecisionError(error.message, error.data as DecisionErrorData, { cause: error });
    }
    return error;
}
