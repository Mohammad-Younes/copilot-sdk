/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

import type { MessageConnection } from "vscode-jsonrpc/node";
import { createInternalServerRpc, createServerRpc } from "../src/generated/rpc.js";

/**
 * Opens a process file log, writes one record, reads the sibling AHP log path,
 * then closes the log. Only the CLI host's canonical process log has an AHP
 * sibling; an exact host-granted target returns `undefined`.
 */
export async function fileLogAhpPath(
    connection: MessageConnection,
    message: string
): Promise<string | undefined> {
    const file = createServerRpc(connection).logging.file;
    const resource = await file.open({});
    try {
        await file.write({ ...resource, operation: "error", message });
        const { path } = await createInternalServerRpc(connection).logging.file.ahpPath(resource);
        return path;
    } finally {
        await file.close(resource);
    }
}

/**
 * Asks the runtime to forward its own log records to this connection as host
 * log events. Only a trusted CLI host connection may call this; it is the
 * fallback when the CLI cannot open its process log.
 */
export async function forwardRuntimeLogs(connection: MessageConnection): Promise<void> {
    await createInternalServerRpc(connection).logging.runtime.forward({ maxLevel: "warning" });
}
