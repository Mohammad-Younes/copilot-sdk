// Copyright (c) Microsoft Corporation. All rights reserved.

package rpc

import "testing"

func TestHostStartResultPreservesExistingUnkeyedLiterals(t *testing.T) {
	token, url := "secret", "ws://127.0.0.1:12345"
	result := HostStartResult{nil, "host", nil, &token, &url}
	if result.Token != &token || result.URL != &url {
		t.Fatal("legacy readiness fields changed position")
	}
}

func TestHostReadyRequestPreservesExistingUnkeyedLiterals(t *testing.T) {
	address, environmentID, token := "ws://127.0.0.1:12345", "environment", "secret"
	request := HostReadyRequest{&address, &environmentID, &token}
	if request.Address != &address || request.EnvironmentID != &environmentID || request.Token != &token {
		t.Fatal("legacy readiness fields changed position")
	}
}
