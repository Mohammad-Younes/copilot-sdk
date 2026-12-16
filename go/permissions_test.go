package copilot_test

import (
	"encoding/json"
	"testing"

	copilot "github.com/microsoft/copilot-sdk/go/v2"
	"github.com/microsoft/copilot-sdk/go/v2/rpc"
)

func TestApproveAllApprovesOrdinaryRequest(t *testing.T) {
	decision, err := copilot.PermissionHandler.ApproveAll(
		&copilot.PermissionRequestRead{},
		copilot.PermissionInvocation{SessionID: "session-1"},
	)
	if err != nil {
		t.Fatal(err)
	}
	if _, ok := decision.(*rpc.PermissionDecisionApproveOnce); !ok {
		t.Fatalf("expected PermissionDecisionApproveOnce, got %T", decision)
	}
}

func TestApproveAllRejectsManagedSettingsSession(t *testing.T) {
	decision, err := copilot.PermissionHandler.ApproveAll(
		&copilot.PermissionRequestRead{},
		copilot.PermissionInvocation{
			SessionID:              "session-1",
			ManagedSettingsEnabled: true,
		},
	)
	if err == nil {
		t.Fatal("expected managed settings error")
	}
	if decision != nil {
		t.Fatalf("expected no decision, got %T", decision)
	}
}

func TestApproveAllLeavesManagedRequestPending(t *testing.T) {
	decision, err := copilot.PermissionHandler.ApproveAll(
		&copilot.PermissionRequestRead{ManagedApprovalRequired: ptrTo(true)},
		copilot.PermissionInvocation{SessionID: "session-1"},
	)
	if err != nil {
		t.Fatal(err)
	}
	if _, ok := decision.(*rpc.PermissionDecisionNoResult); !ok {
		t.Fatalf("expected PermissionDecisionNoResult, got %T", decision)
	}
}

func TestRawPermissionRequestWithMalformedJSONRequiresManagedApproval(t *testing.T) {
	request := rpc.RawPermissionRequest{Raw: json.RawMessage(`{"managedApprovalRequired":`)}
	if !request.RequiresManagedApproval() {
		t.Fatal("expected malformed raw request to fail closed")
	}
}

func TestAcceptAssistedApprovalAttributesDecision(t *testing.T) {
	result := copilot.AcceptAssistedApproval()
	if _, ok := result.PermissionDecision.(*rpc.PermissionDecisionApproveOnce); !ok {
		t.Fatalf("expected ApproveOnce, got %T", result.PermissionDecision)
	}
	if result.DecisionContext == nil {
		t.Fatal("expected non-nil DecisionContext")
	}
	if result.DecisionContext.Source != copilot.PermissionDecisionSourceAssistedApproval ||
		result.DecisionContext.Surface != copilot.PermissionDecisionSurfaceSDK ||
		result.DecisionContext.Outcome != copilot.PermissionDecisionOutcomeAutoApproved ||
		result.DecisionContext.ResponseCapability != nil {
		t.Fatalf("unexpected DecisionContext: %+v", result.DecisionContext)
	}
}

func TestPermissionInvocationApprovalPolicyHelpers(t *testing.T) {
	var zero copilot.PermissionInvocation
	if zero.HostAutoApprovalAllowed() || zero.CanAcceptAssistedApproval() || !zero.RequiresHumanApproval() {
		t.Fatal("expected zero-value PermissionInvocation to fail closed to human approval")
	}
	assistedOnly := copilot.PermissionInvocation{
		ApprovalPolicy: &copilot.PermissionApprovalPolicy{
			HostAutoApprovalAllowed:   false,
			CanAcceptAssistedApproval: true,
		},
	}
	if assistedOnly.HostAutoApprovalAllowed() || !assistedOnly.CanAcceptAssistedApproval() || assistedOnly.RequiresHumanApproval() {
		t.Fatalf("unexpected policy booleans for assisted-only: %+v", assistedOnly.ApprovalPolicy)
	}
	humanOnly := copilot.PermissionInvocation{
		ApprovalPolicy: &copilot.PermissionApprovalPolicy{
			HostAutoApprovalAllowed:   false,
			CanAcceptAssistedApproval: false,
		},
	}
	if humanOnly.HostAutoApprovalAllowed() || humanOnly.CanAcceptAssistedApproval() || !humanOnly.RequiresHumanApproval() {
		t.Fatalf("unexpected policy booleans for human-only: %+v", humanOnly.ApprovalPolicy)
	}
}

func ptrTo[T any](value T) *T {
	return &value
}
