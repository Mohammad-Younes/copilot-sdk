/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

import type { CopilotClient } from "../src/index.js";

/** Read the optional HEAD commit without a merge-base probe. Uses an internal SDK method. */
export async function readHeadCommit(client: CopilotClient, cwd: string) {
    const context = await client["internalRpc"].git.workingDirectoryContext({
        cwd,
        includeBaseCommit: false,
    });
    return context.headCommit;
}
