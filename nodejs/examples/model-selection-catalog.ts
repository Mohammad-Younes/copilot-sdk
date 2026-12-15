/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

import type { CopilotSession } from "../src/index.js";

/** Read selection facts without discovery or a change to the live selection. */
export async function formatSelectionCatalog(
    session: CopilotSession,
    excludedModelIds: string[] = []
): Promise<string> {
    const catalog = await session["internalRpc"].model.getSelectionCatalog({
        excludedModelIds,
    });
    return JSON.stringify(
        {
            ready: catalog.ready,
            availableModelIds: catalog.available.map((index) => catalog.models[index].modelId),
            defaultModelId: catalog.defaultModelId,
            billingIdentity: catalog.billingIdentity,
        },
        null,
        2
    );
}
