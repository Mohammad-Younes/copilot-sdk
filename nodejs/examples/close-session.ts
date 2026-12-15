/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

import assert from "node:assert/strict";
import { pathToFileURL } from "node:url";
import { CopilotClient, RuntimeConnection } from "../src/index.js";

export async function closeExampleSession(client: CopilotClient, workingDirectory: string) {
    const session = await client.createSession({
        workingDirectory,
        tools: { availableTools: [] },
        enableConfigDiscovery: false,
        extensions: { enabled: false },
    });
    try {
        await client.rpc.sessions.close({ sessionId: session.sessionId });
        await assert.rejects(session.getEvents(), /not found|unknown session/i);
        console.log("The SDK closed the session.");
    } finally {
        await session.disconnect();
    }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
    const [runtimePath, workingDirectory, baseDirectory] = process.argv.slice(2);
    if (!runtimePath || !workingDirectory || !baseDirectory) {
        throw new Error(
            "Usage: close-session.ts <runtime-path> <working-directory> <settings-directory>"
        );
    }
    await using client = new CopilotClient({
        mode: "empty",
        runtime: RuntimeConnection.forSpawnedStdio({ path: runtimePath, baseDirectory }),
        github: { token: "", useLoggedInUser: false },
    });
    await closeExampleSession(client, workingDirectory);
}
