/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

import { execFile } from "node:child_process";
import { promisify } from "node:util";

/** The host owns this Git call; the SDK has no equivalent commit-subject method. */
export async function readRecentCommitSubjects(
    cwd: string,
    count: number,
    env: NodeJS.ProcessEnv = process.env
) {
    const { stdout } = await promisify(execFile)(
        "git",
        ["log", '--pretty=format:"%s"', "-n", String(count)],
        { cwd, env, encoding: "utf8", windowsHide: true }
    );
    return stdout.replaceAll("\r\n", "\n").split("\n");
}
