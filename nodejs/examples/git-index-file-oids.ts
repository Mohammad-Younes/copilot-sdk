/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

import { execFile } from "node:child_process";
import { promisify } from "node:util";

const exec = promisify(execFile);

/** Host-owned OS Git example, not an SDK replacement for the retired native method. */
export async function readIndexFileOids(
    basePath: string,
    env: NodeJS.ProcessEnv = process.env
): Promise<Record<string, string>> {
    const { stdout } = await exec(
        "git",
        [
            "--no-optional-locks",
            "ls-files",
            "--recurse-submodules",
            "--format=%(objectname)_%(path)",
            "-z",
        ],
        { cwd: basePath, env, encoding: "utf8", windowsHide: true }
    );
    return Object.fromEntries(
        stdout
            .split("\0")
            .filter(Boolean)
            .map((record) => {
                const match = /^([0-9a-f]{40})_([\s\S]+)$/.exec(record);
                if (!match) {
                    throw new Error(`Unexpected "git ls-files" output: ${record}`);
                }
                return [match[2], match[1]];
            })
    );
}

if (import.meta.main) {
    const basePath = process.argv[2];
    if (!basePath) {
        throw new Error("Usage: node git-index-file-oids.ts <directory>");
    }
    console.log(JSON.stringify(await readIndexFileOids(basePath), null, 2));
}
