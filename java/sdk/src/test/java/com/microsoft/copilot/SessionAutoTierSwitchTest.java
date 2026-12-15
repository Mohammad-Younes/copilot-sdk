/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

package com.microsoft.copilot;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertDoesNotThrow;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.ObjectMapper;
import com.microsoft.copilot.rpc.AutoTier;
import com.microsoft.copilot.rpc.ElicitationParams;
import com.microsoft.copilot.rpc.ElicitationSchema;
import com.microsoft.copilot.rpc.SessionCapabilities;
import com.microsoft.copilot.rpc.SessionUiCapabilities;
import com.microsoft.copilot.rpc.SetModelOptions;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.Timeout;

/**
 * Verifies the wire payloads produced by Auto routing preference switches.
 * <p>
 * The runtime treats an explicit {@code null} {@code autoTier} (return to
 * provider-default routing) differently from an absent one (leave the
 * preference unchanged), so these tests assert on the raw JSON.
 */
@AllowCopilotExperimental
// Hang guard only. A separate thread because the stub's blocking socket read
// ignores interrupts.
@Timeout(value = 60, unit = TimeUnit.SECONDS, threadMode = Timeout.ThreadMode.SEPARATE_THREAD)
class SessionAutoTierSwitchTest {

    @Test
    void nullRequiredValuesPreserveOmittedWireFields() throws Exception {
        try (var sockets = new SocketPair()) {
            var session = new CopilotSession("sess-validation", sockets.client());
            session.setCapabilities(new SessionCapabilities().setUi(new SessionUiCapabilities().setElicitation(true)));
            var stub = sockets.stubServer();

            var elicitation = assertDoesNotThrow(() -> session.getUi().elicitation(
                    new ElicitationParams().setRequestedSchema(new ElicitationSchema().setProperties(Map.of()))));
            assertFalse(stub.acknowledge(elicitation).path("params").has("message"));

            elicitation = assertDoesNotThrow(() -> session.getUi().elicitation(
                    new ElicitationParams().setMessage("Choose").setRequestedSchema(new ElicitationSchema())));
            assertFalse(stub.acknowledge(elicitation).path("params").path("requestedSchema").has("properties"));

            var confirmation = assertDoesNotThrow(() -> session.getUi().confirm(null));
            assertFalse(stub.acknowledge(confirmation).path("params").has("message"));

            var selection = assertDoesNotThrow(() -> session.getUi().select(null, new String[]{"one"}));
            assertFalse(stub.acknowledge(selection).path("params").has("message"));

            var input = assertDoesNotThrow(() -> session.getUi().input(null, null));
            assertFalse(stub.acknowledge(input).path("params").has("message"));

            var log = assertDoesNotThrow(() -> session.log(null, null, null, null));
            assertFalse(stub.acknowledge(log).path("params").has("message"));
        }
    }

    @Test
    void customTierRoundTripsAcrossConvenienceAndGeneratedApis() throws Exception {
        ObjectMapper mapper = JsonRpcClient.getObjectMapper();
        AutoTier tier = AutoTier.fromValue("premium-v2");
        assertEquals("\"premium-v2\"", mapper.writeValueAsString(tier));
        assertEquals(tier, mapper.readValue("\"premium-v2\"", AutoTier.class));
        var generated = mapper.readValue("\"premium-v2\"", com.microsoft.copilot.generated.rpc.AutoTier.class);
        assertEquals("premium-v2", generated.getValue());
        assertEquals("\"premium-v2\"", mapper.writeValueAsString(generated));
        assertEquals(AutoTier.BALANCE, AutoTier.fromValue("balance"));
    }

    @Test
    void legacy_model_switch_preserves_reasoning_and_omits_provider() throws Exception {
        try (var sockets = new SocketPair()) {
            var session = new CopilotSession("sess-legacy", sockets.client());
            var future = session.setModel("gpt-5", "high");
            var params = sockets.stubServer().acknowledge(future).get("params");
            assertEquals("gpt-5", params.get("modelId").asText());
            assertEquals("high", params.get("reasoningEffort").asText());
            assertFalse(params.has("providerId"));
            assertFalse(params.has("autoTier"));
        }
    }

    @Test
    void model_switch_with_summary_preserves_its_wire_fields() throws Exception {
        try (var sockets = new SocketPair()) {
            var session = new CopilotSession("sess-summary", sockets.client());
            var future = session.setModel("gpt-5", "high", "concise", null);
            var params = sockets.stubServer().acknowledge(future).get("params");
            assertEquals("gpt-5", params.get("modelId").asText());
            assertEquals("high", params.get("reasoningEffort").asText());
            assertEquals("concise", params.get("reasoningSummary").asText());
            assertFalse(params.has("providerId"));
            assertFalse(params.has("autoTier"));
        }
    }

    @Test
    void positional_model_switch_overloads_accept_null_model_and_omit_it() throws Exception {
        try (var sockets = new SocketPair()) {
            var session = new CopilotSession("sess-null-model", sockets.client());
            var stub = sockets.stubServer();

            var future = session.setModel((String) null);
            assertNullModelWasOmitted(stub.acknowledge(future).get("params"));
            future = session.setModel((String) null, (String) null);
            assertNullModelWasOmitted(stub.acknowledge(future).get("params"));
            future = session.setModel((String) null, (String) null,
                    (com.microsoft.copilot.rpc.ModelCapabilitiesOverride) null);
            assertNullModelWasOmitted(stub.acknowledge(future).get("params"));
            future = session.setModel((String) null, (String) null, (String) null,
                    (com.microsoft.copilot.rpc.ModelCapabilitiesOverride) null);
            assertNullModelWasOmitted(stub.acknowledge(future).get("params"));
        }
    }

    @Test
    void setModel_preserves_open_auto_tiers_and_capability_values() throws Exception {
        try (var sockets = new SocketPair()) {
            var session = new CopilotSession("sess-capabilities", sockets.client());
            var stub = sockets.stubServer();
            var capabilities = new com.microsoft.copilot.rpc.ModelCapabilitiesOverride()
                    .setSupports(new com.microsoft.copilot.rpc.ModelCapabilitiesOverride.Supports().setVision(false)
                            .setReasoningEffort(true))
                    .setLimits(new com.microsoft.copilot.rpc.ModelCapabilitiesOverride.Limits().setMaxPromptTokens(0));

            var future = session.setModel(new SetModelOptions().setModel("auto")
                    .setAutoTier(AutoTier.fromValue("provider-future-tier")).setReasoningEffort("xhigh")
                    .setReasoningSummary("detailed").setModelCapabilities(capabilities));

            var params = stub.acknowledge(future).get("params");
            assertEquals("sess-capabilities", params.path("sessionId").asText());
            assertEquals("provider-future-tier", params.path("autoTier").asText());
            assertEquals("xhigh", params.path("reasoningEffort").asText());
            assertEquals("detailed", params.path("reasoningSummary").asText());
            assertFalse(params.path("modelCapabilities").path("supports").path("vision").asBoolean());
            assertTrue(params.path("modelCapabilities").path("supports").path("reasoningEffort").asBoolean());
            assertEquals(0, params.path("modelCapabilities").path("limits").path("max_prompt_tokens").asInt());
        }
    }

    @Test
    void setModel_omits_autoTier_when_no_preference_is_requested() throws Exception {
        try (var sockets = new SocketPair()) {
            var session = new CopilotSession("sess-1", sockets.client());
            var stub = sockets.stubServer();

            var future = session.setModel(new SetModelOptions().setModel("auto"));

            var params = stub.acknowledge(future).get("params");
            assertEquals("auto", params.get("modelId").asText());
            assertFalse(params.has("autoTier"), "an unset preference must not appear on the wire");

            future = session.setModel(new SetModelOptions().setModel("auto").setAutoTier(null));
            assertFalse(stub.acknowledge(future).path("params").has("autoTier"),
                    "a null convenience option must leave the preference unchanged");
        }
    }

    @Test
    void setModel_omits_reasoningEffort_when_unset() throws Exception {
        try (var sockets = new SocketPair()) {
            var session = new CopilotSession("sess-unset-effort", sockets.client());

            var future = session.setModel(new SetModelOptions().setModel("auto").setAutoTier(AutoTier.FAST));

            var params = sockets.stubServer().acknowledge(future).get("params");
            assertEquals("fast", params.path("autoTier").asText());
            assertFalse(params.has("reasoningEffort"), "an unset effort must not reset the current override");
        }
    }

    @Test
    void setModel_sends_explicit_null_reasoningEffort_when_resetting() throws Exception {
        try (var sockets = new SocketPair()) {
            var session = new CopilotSession("sess-reset-effort", sockets.client());
            var options = new SetModelOptions().setModel("auto").setReasoningEffort(null);

            var future = session.setModel(options);
            var reset = sockets.stubServer().acknowledge(future).get("params");
            assertTrue(reset.has("reasoningEffort"), "an explicit reset must be present: " + reset);
            assertTrue(reset.get("reasoningEffort").isNull(), "an explicit reset must send JSON null: " + reset);

            options.setReasoningEffort("high");
            future = session.setModel(options);
            assertEquals("high",
                    sockets.stubServer().acknowledge(future).path("params").path("reasoningEffort").asText());

            options.setReasoningEffort(null);
            future = session.setModel(options);
            var reusedReset = sockets.stubServer().acknowledge(future).get("params");
            assertTrue(reusedReset.has("reasoningEffort"),
                    "a reused option must preserve an explicit reset: " + reusedReset);
            assertTrue(reusedReset.get("reasoningEffort").isNull());
        }
    }

    @Test
    void setModel_sends_requested_autoTier() throws Exception {
        try (var sockets = new SocketPair()) {
            var session = new CopilotSession("sess-2", sockets.client());
            var stub = sockets.stubServer();

            var future = session.setModel(
                    new SetModelOptions().setModel("auto").setAutoTier(AutoTier.FAST).setReasoningEffort("high"));

            var sent = stub.acknowledge(future);
            assertEquals("session.model.switchTo", sent.get("method").asText());
            var params = sent.get("params");
            assertEquals("fast", params.get("autoTier").asText());
            assertEquals("high", params.get("reasoningEffort").asText());
            assertEquals("sess-2", params.get("sessionId").asText());
        }
    }

    @Test
    void setModel_sends_explicit_null_autoTier_when_clearing() throws Exception {
        try (var sockets = new SocketPair()) {
            var session = new CopilotSession("sess-3", sockets.client());
            var stub = sockets.stubServer();

            var future = session.setModel(new SetModelOptions().setModel("auto").setResetAutoTier(true));

            var sent = stub.acknowledge(future);
            assertEquals("session.model.switchTo", sent.get("method").asText());
            var params = sent.get("params");
            assertTrue(params.has("autoTier"), "clearing must send the property");
            assertTrue(params.get("autoTier").isNull(), "clearing must send an explicit null");
            assertEquals("sess-3", params.get("sessionId").asText());
        }
    }

    @Test
    void setModel_rejects_a_tier_combined_with_clearing() throws Exception {
        try (var sockets = new SocketPair()) {
            var session = new CopilotSession("sess-4", sockets.client());

            var options = new SetModelOptions().setModel("auto").setAutoTier(AutoTier.BALANCE).setResetAutoTier(true);

            assertThrows(IllegalArgumentException.class, () -> session.setModel(options));
        }
    }

    @Test
    void setModel_requires_a_model() throws Exception {
        try (var sockets = new SocketPair()) {
            var session = new CopilotSession("sess-5", sockets.client());

            assertThrows(IllegalArgumentException.class, () -> session.setModel(new SetModelOptions()));
            assertThrows(IllegalArgumentException.class, () -> session.setModel((SetModelOptions) null));
            assertEquals(0, sockets.serverSocket.getInputStream().available(), "Invalid options must not send an RPC");
        }
    }

    @Test
    void switchModel_returns_applied_outcome() throws Exception {
        try (var sockets = new SocketPair()) {
            var session = new CopilotSession("sess-switch-applied", sockets.client());
            var runtime = new ModelSwitchRuntime(sockets.stubServer(), false);

            var pending = session.switchModel(new SetModelOptions().setModel("gpt-4.1"));
            runtime.serveOne();
            var result = pending.get();

            assertEquals("applied", result.status());
            assertEquals("gpt-4.1", result.modelId());
            assertEquals("gpt-4.1", runtime.activeModel);
        }
    }

    @Test
    void switchModel_surfaces_required_confirmation() throws Exception {
        try (var sockets = new SocketPair()) {
            var session = new CopilotSession("sess-switch-confirm", sockets.client());
            var runtime = new ModelSwitchRuntime(sockets.stubServer(), true);

            var pending = session.switchModel(new SetModelOptions().setModel("gpt-4.1"));
            var params = runtime.serveOne();
            var result = pending.get();

            assertFalse(params.has("compactionDecision"), "an unanswered switch must not send a decision");
            assertEquals("confirmation_required", result.status());
            assertEquals("claude-sonnet-4.6", result.modelId());
            assertEquals(64000.0, result.confirmation().targetLimit());
            assertEquals("Claude Sonnet 4.6", result.confirmation().historyConversionModelDisplayName());
            assertEquals("claude-sonnet-4.6", runtime.activeModel);
        }
    }

    @Test
    void switchModel_long_context_applies_without_compaction() throws Exception {
        try (var sockets = new SocketPair()) {
            var session = new CopilotSession("sess-switch-long-context", sockets.client());
            var runtime = new ModelSwitchRuntime(sockets.stubServer(), true);
            var first = session.switchModel(new SetModelOptions().setModel("gpt-4.1"));
            var firstParams = runtime.serveOne();
            assertFalse(firstParams.has("contextTier"));
            assertEquals(256000.0, first.get().confirmation().longContextLimit());

            var pending = session.switchModel(new SetModelOptions().setModel("gpt-4.1").setContextTier("long_context"));
            var params = runtime.serveOne();
            assertEquals("long_context", params.path("contextTier").asText());
            assertFalse(params.has("compactionDecision"));
            assertEquals("applied", pending.get().status());
            assertEquals("gpt-4.1", runtime.activeModel);
        }
    }

    @Test
    void switchModel_compact_decision_applies_switch() throws Exception {
        try (var sockets = new SocketPair()) {
            var session = new CopilotSession("sess-switch-compact", sockets.client());
            var runtime = new ModelSwitchRuntime(sockets.stubServer(), true);
            var first = session.switchModel(new SetModelOptions().setModel("gpt-4.1"));
            runtime.serveOne();
            assertEquals("confirmation_required", first.get().status());

            var pending = session
                    .switchModel(new SetModelOptions().setModel("gpt-4.1").setCompactionDecision("compact"));
            var params = runtime.serveOne();
            var result = pending.get();

            assertEquals("compact", params.path("compactionDecision").asText());
            assertEquals("applied", result.status());
            assertEquals("gpt-4.1", result.modelId());
            assertEquals("gpt-4.1", runtime.activeModel);
        }
    }

    @Test
    void switchModel_cancel_decision_keeps_model() throws Exception {
        try (var sockets = new SocketPair()) {
            var session = new CopilotSession("sess-switch-cancel", sockets.client());
            var runtime = new ModelSwitchRuntime(sockets.stubServer(), true);
            var first = session.switchModel(new SetModelOptions().setModel("gpt-4.1"));
            runtime.serveOne();
            assertEquals("confirmation_required", first.get().status());

            var pending = session
                    .switchModel(new SetModelOptions().setModel("gpt-4.1").setCompactionDecision("cancel"));
            var params = runtime.serveOne();
            var result = pending.get();

            assertEquals("cancel", params.path("compactionDecision").asText());
            assertEquals("cancelled", result.status());
            assertEquals("claude-sonnet-4.6", result.modelId());
            assertEquals("claude-sonnet-4.6", runtime.activeModel);
        }
    }

    /**
     * Mirrors the runtime's switch contract: without a decision a switch that needs
     * compaction changes nothing and asks for one.
     */
    @Test
    void setModel_reports_required_confirmation_as_typed_exception() throws Exception {
        try (var sockets = new SocketPair()) {
            var session = new CopilotSession("sess-set-confirm", sockets.client());
            var runtime = new ModelSwitchRuntime(sockets.stubServer(), true);

            var options = session.setModel(new SetModelOptions().setModel("gpt-4.1"));
            var params = runtime.serveOne();
            var error = awaitConfirmationRequired(options);

            assertFalse(params.has("compactionDecision"), "an unanswered switch must not send a decision");
            assertEquals("confirmation_required", error.getResult().status());
            assertEquals("claude-sonnet-4.6", error.getResult().modelId());
            assertEquals("GPT-4.1", error.getResult().confirmation().targetModelDisplayName());
            assertEquals(120000.0, error.getResult().confirmation().currentTokens());
            assertEquals(64000.0, error.getResult().confirmation().targetLimit());
            assertEquals("Claude Sonnet 4.6", error.getResult().confirmation().historyConversionModelDisplayName());
            assertEquals("claude-sonnet-4.6", runtime.activeModel);

            var plain = session.setModel("gpt-4.1");
            runtime.serveOne();
            assertEquals("confirmation_required", awaitConfirmationRequired(plain).getResult().status());
            var effort = session.setModel("gpt-4.1", "high");
            runtime.serveOne();
            assertEquals("confirmation_required", awaitConfirmationRequired(effort).getResult().status());
            assertEquals("claude-sonnet-4.6", runtime.activeModel);
        }
    }

    @Test
    void setModel_completes_when_switch_applied() throws Exception {
        try (var sockets = new SocketPair()) {
            var session = new CopilotSession("sess-set-applied", sockets.client());
            var runtime = new ModelSwitchRuntime(sockets.stubServer(), false);

            var options = session.setModel(new SetModelOptions().setModel("gpt-4.1"));
            runtime.serveOne();
            assertNull(options.get());
            assertEquals("gpt-4.1", runtime.activeModel);

            var plain = session.setModel("gpt-5.4");
            runtime.serveOne();
            assertNull(plain.get());
            assertEquals("gpt-5.4", runtime.activeModel);
        }
    }

    private static ModelSwitchConfirmationRequiredException awaitConfirmationRequired(CompletableFuture<Void> pending) {
        var failure = assertThrows(ExecutionException.class, () -> pending.get());
        return assertInstanceOf(ModelSwitchConfirmationRequiredException.class, failure.getCause());
    }

    private static final class ModelSwitchRuntime {

        private final StubServer stub;
        private final boolean needsCompaction;
        private String activeModel = "claude-sonnet-4.6";

        ModelSwitchRuntime(StubServer stub, boolean needsCompaction) {
            this.stub = stub;
            this.needsCompaction = needsCompaction;
        }

        JsonNode serveOne() throws Exception {
            var request = stub.readOneMessage();
            assertEquals("session.model.switchTo", request.path("method").asText());
            var params = request.path("params");
            var decision = params.path("compactionDecision").asText(null);
            var result = new LinkedHashMap<String, Object>();
            if ("cancel".equals(decision)) {
                result.put("status", "cancelled");
            } else if (needsCompaction && !"compact".equals(decision)
                    && !"long_context".equals(params.path("contextTier").asText())) {
                result.put("status", "confirmation_required");
                result.put("confirmation",
                        Map.of("targetModelDisplayName", "GPT-4.1", "currentTokens", 120000, "targetLimit", 64000,
                                "longContextLimit", 256000, "historyConversionModelDisplayName", "Claude Sonnet 4.6"));
            } else {
                activeModel = params.path("modelId").asText();
                result.put("status", "applied");
            }
            result.put("modelId", activeModel);
            result.put("deferred", false);
            stub.respond(request, result);
            return params;
        }
    }

    private static void assertNullModelWasOmitted(JsonNode params) {
        assertEquals("sess-null-model", params.path("sessionId").asText());
        assertFalse(params.has("modelId"));
    }

    @Test
    void setAutoTier_sends_the_requested_tier() throws Exception {
        try (var sockets = new SocketPair()) {
            var session = new CopilotSession("sess-6", sockets.client());
            var stub = sockets.stubServer();

            var future = session.setAutoTier(AutoTier.FAST);

            var sent = stub.acknowledge(future);
            assertEquals("session.model.switchAutoTier", sent.get("method").asText());
            var params = sent.get("params");
            assertEquals("fast", params.get("autoTier").asText());
            assertEquals("sess-6", params.get("sessionId").asText());
        }
    }

    @Test
    void setAutoTier_sends_explicit_null_for_provider_default_routing() throws Exception {
        try (var sockets = new SocketPair()) {
            var session = new CopilotSession("sess-7", sockets.client());
            var stub = sockets.stubServer();

            var future = session.setAutoTier(null);

            var sent = stub.acknowledge(future);
            assertEquals("session.model.switchAutoTier", sent.get("method").asText());
            var params = sent.get("params");
            assertTrue(params.has("autoTier"), "returning to provider-default routing must send the property");
            assertTrue(params.get("autoTier").isNull(), "returning to provider-default routing must send null");
            assertEquals("sess-7", params.get("sessionId").asText());
        }
    }

    /**
     * Loopback socket pair; the client side backs a real {@link JsonRpcClient} and
     * the server side exposes the raw outbound messages.
     */
    private static final class SocketPair implements AutoCloseable {

        private final Socket clientSocket;
        private final Socket serverSocket;
        private final JsonRpcClient rpcClient;

        SocketPair() throws Exception {
            var loopback = InetAddress.getLoopbackAddress();
            try (var ss = new ServerSocket(0, 1, loopback)) {
                clientSocket = new Socket(loopback, ss.getLocalPort());
                serverSocket = ss.accept();
            }
            rpcClient = JsonRpcClient.fromSocket(clientSocket);
        }

        JsonRpcClient client() {
            return rpcClient;
        }

        StubServer stubServer() {
            return new StubServer(serverSocket);
        }

        @Override
        public void close() throws Exception {
            rpcClient.close();
            clientSocket.close();
            serverSocket.close();
        }
    }

    /** Reads Content-Length framed JSON-RPC messages from the server socket. */
    private static final class StubServer {

        private static final ObjectMapper MAPPER = JsonRpcClient.getObjectMapper();

        private final InputStream in;
        private final OutputStream out;

        StubServer(Socket socket) {
            try {
                this.in = socket.getInputStream();
                this.out = socket.getOutputStream();
            } catch (Exception e) {
                throw new RuntimeException(e);
            }
        }

        JsonNode acknowledge(CompletableFuture<?> future) throws Exception {
            var request = readOneMessage();
            var result = MAPPER.createObjectNode();
            switch (request.path("method").asText()) {
                case "session.ui.elicitation" -> result.put("action", "cancel");
                case "session.model.switchTo" ->
                    result.put("modelId", request.path("params").path("modelId").asText("auto"));
                case "session.model.switchAutoTier" -> {
                    result.put("status", "pending");
                    result.set("pendingAutoTier", request.path("params").get("autoTier"));
                }
                case "session.log" -> {
                }
                default -> throw new AssertionError("Unexpected RPC: " + request);
            }
            respond(request, result);
            future.get();
            return request;
        }

        void respond(JsonNode request, Object result) throws Exception {
            var response = new LinkedHashMap<String, Object>();
            response.put("jsonrpc", "2.0");
            response.put("id", request.get("id"));
            response.put("result", result);
            byte[] body = MAPPER.writeValueAsBytes(response);
            out.write(("Content-Length: " + body.length + "\r\n\r\n").getBytes(StandardCharsets.US_ASCII));
            out.write(body);
            out.flush();
        }

        JsonNode readOneMessage() throws Exception {
            var header = new StringBuilder();
            int b;
            while ((b = in.read()) != -1) {
                if (b == '\n' && header.toString().endsWith("\r")) {
                    break;
                }
                header.append((char) b);
            }
            in.read();
            in.read();

            String hdr = header.toString().trim();
            int colon = hdr.indexOf(':');
            int len = Integer.parseInt(hdr.substring(colon + 1).trim());
            byte[] body = in.readNBytes(len);
            return MAPPER.readTree(body);
        }
    }
}
