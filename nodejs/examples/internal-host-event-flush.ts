/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

import type { MessageConnection } from "vscode-jsonrpc/node";
import { createInternalServerRpc } from "../src/generated/rpc.js";

export interface HostEventNotification {
    kind: string;
    scope:
        | { type: "global" }
        | { type: "session"; sessionId: string }
        | { type: "connection"; connectionId: number };
    payload: Record<string, unknown>;
}

/**
 * Runs `emit`, then snapshots the connection owner's `host.event` collector
 * when `host.events.flush` resolves. Register the collector before calling this
 * helper; registering another handler would replace the connection's consumer.
 *
 * The flush response follows every host event the runtime emitted before the
 * request, so the snapshot holds each event that `emit` produced.
 */
export async function hostEventsBeforeFlush(
    connection: MessageConnection,
    emit: () => Promise<void>,
    received: readonly HostEventNotification[]
): Promise<HostEventNotification[]> {
    const start = received.length;
    await emit();
    await createInternalServerRpc(connection).host.events.flush();
    return received.slice(start);
}
