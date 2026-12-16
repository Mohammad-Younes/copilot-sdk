/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

const fs = require("node:fs");
const path = require("node:path");

let data = "";
process.stdin.setEncoding("utf8");
process.stdin.on("data", (chunk) => (data += chunk));
process.stdin.on("end", () => {
    const input = JSON.parse(data);
    const outputDirectory = process.argv[2];
    fs.mkdirSync(outputDirectory, { recursive: true });
    const name = `${input.hook_event_name}-${input.tool_use_id ?? "session"}.json`;
    fs.writeFileSync(
        path.join(outputDirectory, name),
        JSON.stringify({
            input,
            cwd: process.cwd(),
            pluginRoot: process.env.PLUGIN_ROOT,
            pluginData: process.env.PLUGIN_DATA,
        })
    );
    if (input.hook_event_name === "SessionStart") {
        process.stdout.write(JSON.stringify({ additional_context: "PORTABLE_SESSION_CONTEXT" }));
    } else if (input.hook_event_name === "UserPromptSubmit") {
        process.stdout.write(JSON.stringify({ additional_context: "PORTABLE_PROMPT_CONTEXT" }));
    } else if (input.hook_event_name === "PreToolUse") {
        process.stdout.write(JSON.stringify({ decision: "allow" }));
    } else if (input.hook_event_name === "PostToolUse") {
        process.stdout.write(
            JSON.stringify({ additional_context: `PORTABLE_POST_${input.tool_use_id}` })
        );
    }
});
