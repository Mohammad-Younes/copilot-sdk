/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

// Set COPILOT_HOME to a private directory before this example starts.
// Run with: pnpm exec tsx src/sdk/nodejs/examples/session-todos.ts <same-checkout copilot-runtime path>
import { resolve } from "node:path";
import { CopilotClient, RuntimeConnection } from "../src/index.js";

const runtimePath = process.argv[2];
const baseDirectory = process.env.COPILOT_HOME;
if (!runtimePath || !baseDirectory) {
    throw new Error("Set COPILOT_HOME and supply the same-checkout copilot-runtime path");
}

await using client = new CopilotClient({
    mode: "coding-agent",
    runtime: RuntimeConnection.forSpawnedStdio({
        path: resolve(runtimePath),
        baseDirectory: resolve(baseDirectory),
    }),
    github: { token: "", useLoggedInUser: false },
});
await using session = await client.createSession({
    enableConfigDiscovery: false,
    extensions: { enabled: false },
});

// This returns all todo rows, not the newest in-progress title.
console.log(JSON.stringify(await session.rpc.plan.readSqlTodos()));
