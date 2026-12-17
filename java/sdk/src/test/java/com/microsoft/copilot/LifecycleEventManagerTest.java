/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

package com.microsoft.copilot;

import static org.junit.jupiter.api.Assertions.*;

import java.util.ArrayList;

import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

import com.microsoft.copilot.rpc.SessionLifecycleEvent;

/**
 * Unit tests for {@link LifecycleEventManager} covering subscribe, unsubscribe,
 * dispatch, typed handlers, wildcard handlers, and error handling paths
 * identified as gaps by JaCoCo.
 */
@CaptureExpectedExceptions
class LifecycleEventManagerTest {

    private LifecycleEventManager manager;

    @BeforeEach
    void setup() {
        manager = new LifecycleEventManager();
    }

    private static SessionLifecycleEvent event(String type) {
        var e = new SessionLifecycleEvent();
        e.setType(type);
        return e;
    }

    // ===== wildcard subscribe / dispatch =====

    @Test
    void wildcardHandlerReceivesAllEvents() {
        var received = new ArrayList<SessionLifecycleEvent>();
        manager.subscribe(received::add);

        manager.dispatch(event("created"));
        manager.dispatch(event("deleted"));

        assertEquals(2, received.size());
        assertEquals("created", received.get(0).getType());
        assertEquals("deleted", received.get(1).getType());
    }

    @Test
    void wildcardUnsubscribeStopsDelivery() throws Exception {
        var received = new ArrayList<SessionLifecycleEvent>();
        AutoCloseable sub = manager.subscribe(received::add);

        manager.dispatch(event("created"));
        assertEquals(1, received.size());

        sub.close();

        manager.dispatch(event("deleted"));
        assertEquals(1, received.size(), "Should not receive events after unsubscribe");
    }

    // ===== typed subscribe / dispatch =====

    @Test
    void typedHandlerReceivesOnlyMatchingEvents() {
        var received = new ArrayList<SessionLifecycleEvent>();
        manager.subscribe("created", received::add);

        manager.dispatch(event("created"));
        manager.dispatch(event("deleted"));

        assertEquals(1, received.size());
        assertEquals("created", received.get(0).getType());
    }

    @Test
    void typedUnsubscribeStopsDelivery() throws Exception {
        var received = new ArrayList<SessionLifecycleEvent>();
        AutoCloseable sub = manager.subscribe("created", received::add);

        manager.dispatch(event("created"));
        assertEquals(1, received.size());

        sub.close();

        manager.dispatch(event("created"));
        assertEquals(1, received.size(), "Should not receive events after unsubscribe");
    }

    // ===== both typed + wildcard =====

    @Test
    void bothTypedAndWildcardReceiveEvent() {
        var typedReceived = new ArrayList<SessionLifecycleEvent>();
        var wildcardReceived = new ArrayList<SessionLifecycleEvent>();

        manager.subscribe("created", typedReceived::add);
        manager.subscribe(wildcardReceived::add);

        manager.dispatch(event("created"));

        assertEquals(1, typedReceived.size());
        assertEquals(1, wildcardReceived.size());
    }

    // ===== dispatch with no handlers =====

    // ===== error handling =====

    @Test
    void typedHandlerExceptionDoesNotPreventOtherHandlers() {
        var received = new ArrayList<SessionLifecycleEvent>();
        var failure = new RuntimeException("typed handler error");

        // First handler throws
        manager.subscribe("created", e -> {
            throw failure;
        });
        // Second handler should still receive the event
        manager.subscribe("created", received::add);

        assertDoesNotThrow(() -> manager.dispatch(event("created")));
        ExpectedExceptionLogs.verify(failure, () -> assertEquals(1, received.size()));
    }

    @Test
    void wildcardHandlerExceptionDoesNotPreventOtherHandlers() {
        var received = new ArrayList<SessionLifecycleEvent>();
        var failure = new RuntimeException("wildcard handler error");

        manager.subscribe(e -> {
            throw failure;
        });
        manager.subscribe(received::add);

        assertDoesNotThrow(() -> manager.dispatch(event("created")));
        ExpectedExceptionLogs.verify(failure, () -> assertEquals(1, received.size()));
    }

    @Test
    void handlerThrowingAnErrorDoesNotPreventOtherHandlers() {
        var typedReceived = new ArrayList<SessionLifecycleEvent>();
        var wildcardReceived = new ArrayList<SessionLifecycleEvent>();

        manager.subscribe("created", e -> {
            throw new AssertionError("typed handler assertion failed");
        });
        manager.subscribe("created", typedReceived::add);
        manager.subscribe(e -> {
            throw new AssertionError("wildcard handler assertion failed");
        });
        manager.subscribe(wildcardReceived::add);

        assertDoesNotThrow(() -> manager.dispatch(event("created")));
        assertEquals(1, typedReceived.size());
        assertEquals(1, wildcardReceived.size());
    }

    @Test
    void handlerThrowingAFatalErrorStillPropagates() {
        var fatal = new OutOfMemoryError("simulated fatal error");
        manager.subscribe("created", e -> {
            throw fatal;
        });

        assertSame(fatal, assertThrows(OutOfMemoryError.class, () -> manager.dispatch(event("created"))));
    }

    // ===== multiple handlers =====

    @Test
    void multipleWildcardHandlersAllReceive() {
        var list1 = new ArrayList<SessionLifecycleEvent>();
        var list2 = new ArrayList<SessionLifecycleEvent>();

        manager.subscribe(list1::add);
        manager.subscribe(list2::add);

        manager.dispatch(event("updated"));

        assertEquals(1, list1.size());
        assertEquals(1, list2.size());
    }

    @Test
    void multipleTypedHandlersAllReceive() {
        var list1 = new ArrayList<SessionLifecycleEvent>();
        var list2 = new ArrayList<SessionLifecycleEvent>();

        manager.subscribe("updated", list1::add);
        manager.subscribe("updated", list2::add);

        manager.dispatch(event("updated"));

        assertEquals(1, list1.size());
        assertEquals(1, list2.size());
    }
}
