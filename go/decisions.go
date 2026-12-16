// Copyright (c) Microsoft Corporation. All rights reserved.

package copilot

import (
	"context"
	"encoding/json"
	"errors"

	"github.com/microsoft/copilot-sdk/go/v2/rpc"
)

// ClientDecisions asks decision models questions about shared context.
// Get one from [Client.Decisions].
//
// Experimental: ClientDecisions is part of an experimental API and may change
// or be removed.
type ClientDecisions struct {
	client *Client
}

// Decisions returns the client's decision-model API.
//
// Experimental: Decisions is part of an experimental API and may change or be
// removed.
func (c *Client) Decisions() *ClientDecisions {
	return &ClientDecisions{client: c}
}

// Ask asks a decision model yes/no, pick-one, or rating questions about shared
// context. It is sessionless, so a host can classify or route a request before
// any session exists. Use [Client.ListDecisionModels] to discover the model
// IDs. It starts the client if needed.
//
// When the runtime rejects the request, the error is a [*DecisionError]; use
// errors.As and branch on its Kind. Other errors are returned unchanged.
//
// Experimental: Ask is part of an experimental API and may change or be
// removed.
func (d *ClientDecisions) Ask(ctx context.Context, request *rpc.DecisionsAskRequest) (*rpc.DecisionsAskResult, error) {
	transport, err := d.client.ensureConnected(ctx)
	if err != nil {
		return nil, err
	}
	result, err := rpc.NewServerRPC(transport).Decisions.Ask(ctx, request)
	if err != nil {
		return nil, toDecisionError(err)
	}
	return result, nil
}

// DecisionError reports that the runtime rejected a decisions.ask request.
// Kind says why; Data holds the full error data, including violations, the
// backend status code and the retry delay. It wraps the original [*RPCError].
//
// Experimental: DecisionError is part of an experimental API and may change or
// be removed.
type DecisionError struct {
	// Kind is the error category to branch on.
	Kind rpc.DecisionErrorKind
	// Data is the full error data the runtime sent.
	Data rpc.DecisionErrorData

	rpcErr *RPCError
}

// Error returns the runtime's error message, or a message built from Kind
// when the error was not created from a runtime response.
func (e *DecisionError) Error() string {
	if e.rpcErr == nil {
		return "decision request failed: " + string(e.Kind)
	}
	return e.rpcErr.Message
}

// Unwrap returns the underlying JSON-RPC error, or nil when there is none.
func (e *DecisionError) Unwrap() error {
	if e.rpcErr == nil {
		return nil
	}
	return e.rpcErr
}

// toDecisionError converts a JSON-RPC error whose data is a DecisionErrorData
// (an object with a string kind) into a *DecisionError.
func toDecisionError(err error) error {
	var rpcErr *RPCError
	if !errors.As(err, &rpcErr) || len(rpcErr.Data) == 0 {
		return err
	}
	var probe struct {
		Kind *string `json:"kind"`
	}
	if json.Unmarshal(rpcErr.Data, &probe) != nil || probe.Kind == nil {
		return err
	}
	var data rpc.DecisionErrorData
	if json.Unmarshal(rpcErr.Data, &data) != nil {
		return err
	}
	return &DecisionError{Kind: data.Kind, Data: data, rpcErr: rpcErr}
}
