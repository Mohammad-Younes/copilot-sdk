package copilot

import (
	"encoding/json"
	"errors"

	"github.com/microsoft/copilot-sdk/go/v2/rpc"
)

// AttributedPermissionResult pairs a permission decision with the context
// saying who decided and how.
//
// The embedded [rpc.PermissionDecision] carries the actual decision. A
// DecisionContext whose Source is [PermissionDecisionSourceHumanResponse] makes
// the runtime record the decision as the person's: it sets
// permission.completed.decisionSource and gives the decision Assisted
// Permissions authority. The runtime accepts that only from the session's
// owning connection; from any other connection the decision applies without
// that authority. Other fields attribute the decision in telemetry.
// It satisfies [rpc.PermissionDecision] itself, so a [PermissionHandlerFunc]
// can return it wherever a plain decision is expected. Prefer constructing it
// through [NewAttributedPermissionResult] rather than by hand.
//
// Experimental: AttributedPermissionResult is part of an experimental API and
// may change or be removed.
type AttributedPermissionResult struct {
	rpc.PermissionDecision
	// DecisionContext describes how and where the decision was reached. When nil
	// the SDK omits it from the wire, preserving legacy behavior.
	DecisionContext *rpc.PermissionDecisionContext
}

// NewAttributedPermissionResult pairs a permission decision with the context
// saying who decided and how; see [AttributedPermissionResult] for what the
// runtime does with it.
//
// The returned value satisfies [rpc.PermissionDecision], so a
// [PermissionHandlerFunc] can return it directly. Passing an already-attributed
// result replaces the previous context rather than nesting it. If result is a
// [rpc.PermissionDecisionNoResult] (attributed or not), the SDK still
// suppresses the response.
//
// Experimental: NewAttributedPermissionResult is part of an experimental API
// and may change or be removed.
func NewAttributedPermissionResult(result rpc.PermissionDecision, decisionContext *rpc.PermissionDecisionContext) *AttributedPermissionResult {
	decision, _ := splitAttribution(result)
	return &AttributedPermissionResult{
		PermissionDecision: decision,
		DecisionContext:    decisionContext,
	}
}

// splitAttribution separates an optionally attributed result into the bare
// decision and its context, returning a nil context when there is none.
//
// Both the pointer and value forms are matched: embedding an interface promotes
// its methods to the value type too, so an AttributedPermissionResult passed by
// value also satisfies [rpc.PermissionDecision] and must not slip through
// unwrapped.
func splitAttribution(result rpc.PermissionDecision) (rpc.PermissionDecision, *rpc.PermissionDecisionContext) {
	switch attributed := result.(type) {
	case *AttributedPermissionResult:
		return attributed.PermissionDecision, attributed.DecisionContext
	case AttributedPermissionResult:
		return attributed.PermissionDecision, attributed.DecisionContext
	}
	return result, nil
}

// AcceptAssistedApproval returns a one-shot permission approval explicitly
// attributed to Assisted Permissions (source "assisted_approval").
//
// Return this from a permission handler when
// invocation.CanAcceptAssistedApproval() is true to record Assisted attribution
// and telemetry cleanly. ResponseCapability is omitted because the helper does
// not know whether the host can prompt interactively.
func AcceptAssistedApproval() *AttributedPermissionResult {
	return NewAttributedPermissionResult(
		&rpc.PermissionDecisionApproveOnce{},
		&PermissionDecisionContext{
			Source:  PermissionDecisionSourceAssistedApproval,
			Surface: PermissionDecisionSurfaceSDK,
			Outcome: PermissionDecisionOutcomeAutoApproved,
		},
	)
}

func jsonRequestFlags(value any) (present bool, managed bool, sandboxBypass bool) {
	if value == nil {
		return false, false, false
	}
	switch raw := value.(type) {
	case *rpc.RawPermissionRequest:
		if raw == nil {
			return false, false, false
		}
		if len(raw.Raw) == 0 {
			return true, true, true
		}
	case rpc.RawPermissionRequest:
		if len(raw.Raw) == 0 {
			return true, true, true
		}
	case *rpc.RawPermissionPromptRequest:
		if raw == nil {
			return false, false, false
		}
		if len(raw.Raw) == 0 {
			return true, true, true
		}
	case rpc.RawPermissionPromptRequest:
		if len(raw.Raw) == 0 {
			return true, true, true
		}
	}
	raw, err := json.Marshal(value)
	if err != nil {
		return true, true, true
	}
	if string(raw) == "null" {
		return false, false, false
	}
	var fields map[string]any
	if json.Unmarshal(raw, &fields) != nil {
		return true, true, true
	}
	check := func(key string) bool {
		flag, ok := fields[key]
		if !ok || flag == nil {
			return false
		}
		b, isBool := flag.(bool)
		return !isBool || b
	}
	return true, check("managedApprovalRequired"), check("requestSandboxBypass")
}

// resolvePermissionApprovalPolicy returns the runtime-computed approval policy
// when present, or falls back conservatively for older runtimes that omit it
// (CanAcceptAssistedApproval: false, HostAutoApprovalAllowed: !managed && !sandboxBypass).
func resolvePermissionApprovalPolicy(
	request PermissionRequest,
	promptRequest rpc.PermissionPromptRequest,
	approvalPolicy *rpc.PermissionApprovalPolicy,
) *rpc.PermissionApprovalPolicy {
	if approvalPolicy != nil {
		return &rpc.PermissionApprovalPolicy{
			HostAutoApprovalAllowed:   approvalPolicy.HostAutoApprovalAllowed,
			CanAcceptAssistedApproval: approvalPolicy.CanAcceptAssistedApproval,
		}
	}
	rawPresent, rawManaged, rawBypass := jsonRequestFlags(request)
	if !rawPresent {
		return &rpc.PermissionApprovalPolicy{
			HostAutoApprovalAllowed:   false,
			CanAcceptAssistedApproval: false,
		}
	}
	_, promptManaged, promptBypass := jsonRequestFlags(promptRequest)
	managed := rawManaged || promptManaged
	sandboxBypass := rawBypass || promptBypass
	return &rpc.PermissionApprovalPolicy{
		HostAutoApprovalAllowed:   !managed && !sandboxBypass,
		CanAcceptAssistedApproval: false,
	}
}

// PermissionHandler provides pre-built OnPermissionRequest implementations.
var PermissionHandler = struct {
	// ApproveAll approves permission requests when managed settings are disabled.
	ApproveAll PermissionHandlerFunc
}{
	ApproveAll: func(request PermissionRequest, invocation PermissionInvocation) (rpc.PermissionDecision, error) {
		if invocation.ManagedSettingsEnabled {
			return nil, errors.New("approveAll cannot be used when managed settings are enabled")
		}
		if request.RequiresManagedApproval() {
			return &rpc.PermissionDecisionNoResult{}, nil
		}
		return &rpc.PermissionDecisionApproveOnce{}, nil
	},
}
