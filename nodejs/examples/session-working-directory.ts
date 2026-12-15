/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

import type { CopilotSession } from "../src/index.js";

/** Reads the current directory through the session's asynchronous SDK route. */
export async function readSessionWorkingDirectory(session: CopilotSession): Promise<string> {
    const { workingDirectory } = await session.rpc.metadata.snapshot();
    console.log(`Session working directory: ${workingDirectory}`);
    return workingDirectory;
}
