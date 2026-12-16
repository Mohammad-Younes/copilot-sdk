package com.microsoft.copilot;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.lang.reflect.Method;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.regex.Pattern;
import java.util.stream.Collectors;

import javax.tools.DiagnosticCollector;
import javax.tools.JavaFileObject;
import javax.tools.ToolProvider;

import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

import com.microsoft.copilot.generated.PermissionApprovalPolicy;
import com.microsoft.copilot.generated.rpc.PermissionDecisionSource;
import com.microsoft.copilot.rpc.PermissionHandler;
import com.microsoft.copilot.rpc.PermissionInvocation;
import com.microsoft.copilot.rpc.PermissionRequest;
import com.microsoft.copilot.rpc.PermissionRequestResult;

class DocumentationSamplesTest {

    @TempDir
    Path compilationDirectory;

    @Test
    void generatedConstructionExamplesCompile() throws IOException {
        Path root = Path.of("").toAbsolutePath();
        compileMarkdownExample(root.resolve("../README.md"), "ConstructionExample");
        compileMarkdownExample(root.resolve("../README.md"), "ReasoningSummaryExample");
        compileMarkdownExample(root.resolve("../README.md"), "UrlPermissionExample");
        compileMarkdownExample(root.resolve("../../docs/runtime-supervised-host.md"), "HostingExample");
        compileMarkdownExample(root.resolve("../../docs/features/usage-and-billing.md"), "ContextInfoExample");
    }

    @Test
    void urlPermissionExampleLeavesManagedRequestsForAHuman() throws Exception {
        compileMarkdownExample(Path.of("").toAbsolutePath().resolve("../README.md"), "UrlPermissionExample");
        PermissionHandler handler;
        try (var loader = new URLClassLoader(new URL[]{compilationDirectory.toUri().toURL()},
                getClass().getClassLoader())) {
            Method factory = loader.loadClass("UrlPermissionExample").getDeclaredMethod("handler");
            factory.setAccessible(true);
            handler = (PermissionHandler) factory.invoke(null);
        }
        var assistedApprove = Map.of("recommendation", "approve");
        var assistedRequireApproval = Map.of("recommendation", "requireApproval");
        var urlPrompt = Map.<String, Object>of("kind", "url", "url", "https://api.example.com/a", "parentDomainPattern",
                "https://*.example.com", "assistedApproval", assistedApprove);
        var managedUrlPrompt = new HashMap<>(urlPrompt);
        managedUrlPrompt.put("managedApprovalRequired", true);

        assertEquals("no-result",
                decide(handler, true, Map.of("kind", "read", "managedApprovalRequired", true)).getKind(),
                "a managed non-URL request must reach a human");
        assertEquals("no-result", decide(handler, true, managedUrlPrompt).getKind(),
                "a URL prompt that still requires a human must not get the domain scope");
        var unmanagedRead = decide(handler, false, Map.of("kind", "read"));
        assertEquals("approve-once", unmanagedRead.getKind());
        assertEquals(null, unmanagedRead.getDecisionContext());
        var clearedCommands = decideWithPolicy(handler, true,
                Map.of("kind", "commands", "assistedApproval", assistedApprove), PermissionApprovalPolicy.builder()
                        .hostAutoApprovalAllowed(false).canAcceptAssistedApproval(true).build());
        assertEquals("approve-once", clearedCommands.getKind(), "Assisted approval cleared this commands prompt");
        assertEquals(PermissionDecisionSource.ASSISTED_APPROVAL, clearedCommands.getDecisionContext().source());
        assertEquals(null, clearedCommands.getDecisionContext().responseCapability());
        assertEquals("no-result",
                decide(handler, true, Map.of("kind", "commands", "assistedApproval", assistedApprove)).getKind(),
                "an older-runtime managed commands prompt without approvalPolicy must fail closed to a human");
        var clearedMcpWithPolicy = decideWithPolicy(handler, true,
                Map.of("kind", "mcp", "assistedApproval", assistedApprove), PermissionApprovalPolicy.builder()
                        .hostAutoApprovalAllowed(false).canAcceptAssistedApproval(true).build());
        assertEquals("approve-once", clearedMcpWithPolicy.getKind(),
                "Runtime approvalPolicy clears Assisted-approved managed mcp prompt");
        assertEquals(PermissionDecisionSource.ASSISTED_APPROVAL, clearedMcpWithPolicy.getDecisionContext().source());
        assertEquals("no-result",
                decide(handler, true, Map.of("kind", "mcp", "assistedApproval", assistedApprove)).getKind(),
                "an older-runtime managed mcp prompt without approvalPolicy must fail closed to a human");
        assertEquals("no-result", decide(handler, true, Map.of("kind", "mcp")).getKind(),
                "an older-runtime mcp prompt without an approving Assisted recommendation must reach a human");
        assertEquals("no-result",
                decide(handler, true, Map.of("kind", "mcp", "assistedApproval", assistedRequireApproval)).getKind(),
                "an mcp prompt without an approve recommendation must not clear the raw requirement");
        assertEquals("no-result",
                decideWithPolicy(handler, true, Map.of("kind", "mcp", "assistedApproval", assistedApprove),
                        PermissionApprovalPolicy.builder().hostAutoApprovalAllowed(false)
                                .canAcceptAssistedApproval(false).build())
                        .getKind(),
                "a managed mcp prompt whose approvalPolicy requires a human must not be approved");
        var clearedCustomWithPolicy = decideWithPolicy(handler, true,
                Map.of("kind", "custom-tool", "assistedApproval", assistedApprove), PermissionApprovalPolicy.builder()
                        .hostAutoApprovalAllowed(false).canAcceptAssistedApproval(true).build());
        assertEquals("approve-once", clearedCustomWithPolicy.getKind(),
                "Runtime approvalPolicy clears Assisted-approved managed custom-tool prompt");
        assertEquals(PermissionDecisionSource.ASSISTED_APPROVAL, clearedCustomWithPolicy.getDecisionContext().source());
        assertEquals("no-result", decide(handler, true, Map.of("kind", "custom-tool")).getKind(),
                "an older-runtime custom-tool prompt without an approving Assisted recommendation must reach a human");
        assertEquals("no-result",
                decide(handler, true, Map.of("kind", "memory", "assistedApproval", assistedApprove)).getKind(),
                "a memory prompt cannot clear the raw requirement");
        assertEquals("no-result",
                decide(handler, false,
                        Map.of("kind", "commands", "requestSandboxBypass", true, "assistedApproval", assistedApprove))
                        .getKind(),
                "a sandbox-bypass prompt must always require a human even with Assisted approval");
        var clearedManagedUrl = decideWithPolicy(handler, true, urlPrompt, PermissionApprovalPolicy.builder()
                .hostAutoApprovalAllowed(false).canAcceptAssistedApproval(true).build());
        assertEquals("approve-once", clearedManagedUrl.getKind(), "Assisted-cleared managed URL prompt stays one-shot");
        assertEquals(PermissionDecisionSource.ASSISTED_APPROVAL, clearedManagedUrl.getDecisionContext().source());
        assertEquals(null, clearedManagedUrl.getDecisionContext().responseCapability());
        var unmanagedUrl = decide(handler, false, urlPrompt);
        assertEquals("approve-for-session", unmanagedUrl.getKind(),
                "Unmanaged URL prompt can use the parent domain session scope");
        assertEquals("https://*.example.com", unmanagedUrl.getDomain());
    }

    private static PermissionRequestResult decide(PermissionHandler handler, boolean managed,
            Map<String, Object> prompt) {
        return decideWithPolicy(handler, managed, prompt, null);
    }

    private static PermissionRequestResult decideWithPolicy(PermissionHandler handler, boolean managed,
            Map<String, Object> prompt, PermissionApprovalPolicy approvalPolicy) {
        var request = PermissionRequest
                .fromJsonValue(Map.of("kind", prompt.get("kind"), "managedApprovalRequired", managed));
        var promptRequest = PermissionRequest.fromJsonValue(prompt);
        var invocation = new PermissionInvocation().setPromptRequest(promptRequest)
                .setApprovalPolicy(CopilotSession.resolveApprovalPolicy(request, promptRequest, approvalPolicy));
        return handler.handle(request, invocation).join();
    }

    @Test
    void modelCapabilitiesJavadocCompilesWithOwningImports() throws IOException {
        String source = Files.readString(Path.of("src/main/java/com/microsoft/copilot/CopilotSession.java"));
        int example = source.indexOf("session.setModel(\"claude-sonnet-4.5\", null,");
        assertTrue(example >= 0, "Missing capability-override Javadoc example");
        int start = source.lastIndexOf("<pre>{@code", example);
        int end = source.indexOf("}</pre>", example);
        assertTrue(start >= 0 && end > start, "Missing Javadoc code delimiters");
        String imports = source.lines().filter(line -> line.startsWith("import ")).collect(Collectors.joining("\n"));
        String code = source.substring(start + "<pre>{@code".length(), end).replaceAll("(?m)^\\s*\\* ?", "");
        compileExample("ModelCapabilitiesExample", imports + """

                class ModelCapabilitiesExample {
                    static void example(com.microsoft.copilot.CopilotSession session) throws Exception {
                """ + code + "\n    }\n}\n");
    }

    private void compileMarkdownExample(Path path, String className) throws IOException {
        var blocks = Pattern.compile("```java\\R(.*?)\\R```", Pattern.DOTALL).matcher(Files.readString(path));
        List<String> examples = new ArrayList<>();
        while (blocks.find()) {
            if (blocks.group(1).contains("class " + className + " ")) {
                examples.add(blocks.group(1));
            }
        }
        assertTrue(examples.size() == 1, () -> path + ": expected exactly one " + className + " example");
        compileExample(className, examples.get(0));
    }

    private void compileExample(String className, String source) throws IOException {
        var compiler = ToolProvider.getSystemJavaCompiler();
        assertNotNull(compiler, "Documentation compilation requires a JDK");
        Path file = compilationDirectory.resolve(className + ".java");
        Files.writeString(file, source);
        var diagnostics = new DiagnosticCollector<JavaFileObject>();
        try (var files = compiler.getStandardFileManager(diagnostics, null, null)) {
            var units = files.getJavaFileObjects(file.toFile());
            String classpath = System.getProperty("surefire.test.class.path", System.getProperty("java.class.path"));
            String modulePath = System.getProperty("jdk.module.path");
            if (modulePath != null && !modulePath.isBlank()) {
                classpath += java.io.File.pathSeparator + modulePath;
            }
            var options = List.of("--release", "17", "-proc:none", "-classpath", classpath, "-d",
                    compilationDirectory.toString());
            assertTrue(compiler.getTask(null, files, diagnostics, options, null, units).call(),
                    () -> className + ": " + diagnostics.getDiagnostics());
        }
    }

    @Test
    void docsAndJbangSamplesSetPermissionHandler() throws IOException {
        for (Path path : documentationFiles()) {
            for (CodeSample sample : codeSamples(path)) {
                String content = stripStringsAndComments(sample.code());
                assertFalse(hasConfigWithoutPermissionHandler(content, "CreateSessionOptions"), () -> sample.location()
                        + " contains CreateSessionOptions sample without permissions.onRequest");
                assertFalse(hasConfigWithoutPermissionHandler(content, "ResumeSessionOptions"), () -> sample.location()
                        + " contains ResumeSessionOptions sample without permissions.onRequest");
                assertFalse(hasSingleArgumentResumeSessionCall(content),
                        () -> sample.location() + " contains removed resumeSession(String) overload");
            }
        }
    }

    private record CodeSample(String location, String code) {
    }

    /**
     * Returns the fenced code blocks of a Markdown file, each on its own, or the
     * whole content of any other file. Prose is skipped because
     * {@link #stripStringsAndComments} would treat its apostrophes as quotes and
     * hide or expose samples by chance.
     */
    private static List<CodeSample> codeSamples(Path path) throws IOException {
        String content = Files.readString(path);
        if (!path.getFileName().toString().endsWith(".md")) {
            return List.of(new CodeSample(path.toString(), content));
        }
        List<CodeSample> samples = new ArrayList<>();
        List<String> lines = content.lines().toList();
        StringBuilder block = null;
        int blockStart = 0;
        for (int i = 0; i < lines.size(); i++) {
            String line = lines.get(i);
            if (line.strip().startsWith("```")) {
                if (block == null) {
                    block = new StringBuilder();
                    blockStart = i + 2;
                } else {
                    samples.add(new CodeSample(path + ":" + blockStart, block.toString()));
                    block = null;
                }
            } else if (block != null) {
                block.append(line).append('\n');
            }
        }
        return samples;
    }

    private static boolean hasConfigWithoutPermissionHandler(String content, String configType) {
        String constructor = "new " + configType + "()";
        int fromIndex = 0;
        while (true) {
            int start = content.indexOf(constructor, fromIndex);
            if (start < 0) {
                return false;
            }
            int end = content.indexOf(';', start);
            if (end < 0) {
                end = content.length();
            }
            if (!content.substring(start, end).contains("setOnRequest(")) {
                return true;
            }
            fromIndex = start + constructor.length();
        }
    }

    private static boolean hasSingleArgumentResumeSessionCall(String content) {
        int fromIndex = 0;
        while (true) {
            int callStart = content.indexOf("resumeSession(", fromIndex);
            if (callStart < 0) {
                return false;
            }
            int index = callStart + "resumeSession(".length();
            int depth = 1;
            int topLevelCommaCount = 0;
            while (index < content.length() && depth > 0) {
                char c = content.charAt(index);
                if (c == '(') {
                    depth++;
                } else if (c == ')') {
                    depth--;
                } else if (c == ',' && depth == 1) {
                    topLevelCommaCount++;
                }
                index++;
            }

            if (depth == 0 && topLevelCommaCount == 0) {
                return true;
            }
            fromIndex = callStart + 1;
        }
    }

    private static String stripStringsAndComments(String input) {
        StringBuilder out = new StringBuilder(input.length());
        int i = 0;
        while (i < input.length()) {
            char c = input.charAt(i);
            if (c == '"' || c == '\'') {
                char quote = c;
                out.append(' ');
                i++;
                while (i < input.length()) {
                    char current = input.charAt(i);
                    out.append(' ');
                    if (current == '\\') {
                        i++;
                        if (i < input.length()) {
                            out.append(' ');
                        }
                    } else if (current == quote) {
                        i++;
                        break;
                    }
                    i++;
                }
                continue;
            }
            if (c == '/' && i + 1 < input.length()) {
                char next = input.charAt(i + 1);
                if (next == '/') {
                    out.append(' ').append(' ');
                    i += 2;
                    while (i < input.length() && input.charAt(i) != '\n') {
                        out.append(' ');
                        i++;
                    }
                    continue;
                }
                if (next == '*') {
                    out.append(' ').append(' ');
                    i += 2;
                    while (i + 1 < input.length() && !(input.charAt(i) == '*' && input.charAt(i + 1) == '/')) {
                        out.append(' ');
                        i++;
                    }
                    if (i + 1 < input.length()) {
                        out.append(' ').append(' ');
                        i += 2;
                    }
                    continue;
                }
            }
            out.append(c);
            i++;
        }
        return out.toString();
    }

    private static List<Path> documentationFiles() throws IOException {
        Path root = Path.of("").toAbsolutePath();
        List<Path> files = new ArrayList<>();
        files.add(root.resolve("../README.md"));
        files.add(root.resolve("jbang-example.java"));
        return files;
    }
}
