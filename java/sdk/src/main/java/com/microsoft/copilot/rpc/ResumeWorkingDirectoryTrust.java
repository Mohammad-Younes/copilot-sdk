/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

package com.microsoft.copilot.rpc;

import com.fasterxml.jackson.annotation.JsonCreator;
import com.fasterxml.jackson.annotation.JsonValue;

/** Scope of a working-directory trust grant available on resume. */
public enum ResumeWorkingDirectoryTrust {
    /** Trust the directory for this live session only. */
    SESSION("session");

    private final String value;

    ResumeWorkingDirectoryTrust(String value) {
        this.value = value;
    }

    /**
     * Returns the protocol value of this trust scope.
     *
     * @return {@code "session"}
     */
    @JsonValue
    public String getValue() {
        return value;
    }

    /**
     * Parses a protocol trust scope.
     *
     * @param value
     *            the protocol value
     * @return the corresponding trust scope
     * @throws IllegalArgumentException
     *             if the value is not a supported scope
     */
    @JsonCreator
    public static ResumeWorkingDirectoryTrust fromValue(String value) {
        for (var scope : values()) {
            if (scope.value.equals(value)) {
                return scope;
            }
        }
        throw new IllegalArgumentException("Unsupported resume working-directory trust scope: " + value);
    }
}
