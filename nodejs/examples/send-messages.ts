/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

import assert from "node:assert/strict";
import { pathToFileURL } from "node:url";
import { CopilotClient, RuntimeConnection } from "../src/index.js";

export async function sendExampleMessages(client: CopilotClient, workingDirectory: string) {
    const session = await client.createSession({
        workingDirectory,
        tools: { availableTools: [] },
        enableConfigDiscovery: false,
        extensions: { enabled: false },
        model: "example/example-model",
        github: { capi: { enabled: false } },
        inference: {
            providers: [
                {
                    name: "example",
                    type: "openai",
                    baseUrl: "http://127.0.0.1:1",
                    apiKey: "example",
                },
            ],
            models: [{ provider: "example", id: "example-model" }],
        },
        hooks: {
            handlers: {
                onUserPromptSubmitted: async (input) => ({
                    additionalContext: "",
                    handled: true,
                    responseContent: `The SDK handled: ${input.prompt}`,
                }),
            },
        },
    });
    try {
        for (const prompt of ["first message", "second message"]) {
            const response = await session.sendAndWait({ prompt });
            assert.ok(response);
            assert.equal(response.data.content, `The SDK handled: ${prompt}`);
            console.log(response.data.content);
        }
    } finally {
        await client.rpc.sessions.close({ sessionId: session.sessionId });
        await session.disconnect();
    }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
    const [runtimePath, workingDirectory, baseDirectory] = process.argv.slice(2);
    if (!runtimePath || !workingDirectory || !baseDirectory) {
        throw new Error(
            "Usage: send-messages.ts <runtime-path> <working-directory> <settings-directory>"
        );
    }
    await using client = new CopilotClient({
        mode: "empty",
        runtime: RuntimeConnection.forSpawnedStdio({ path: runtimePath, baseDirectory }),
        github: { token: "", useLoggedInUser: false },
    });
    await sendExampleMessages(client, workingDirectory);
}
