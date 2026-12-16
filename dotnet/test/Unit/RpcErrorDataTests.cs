/*---------------------------------------------------------------------------------------------
 *  Copyright (c) Microsoft Corporation. All rights reserved.
 *--------------------------------------------------------------------------------------------*/

#if NET
using System.Globalization;
using System.Net;
using System.Net.Sockets;
using System.Text;
#endif
using System.Text.Json;
using Xunit;

namespace Microsoft.Copilot.Test.Unit;

public sealed class RpcErrorDataTests
{
    private const string ErrorMessage = "Request failed";
    private const int ErrorCode = -32042;

    public static TheoryData<string?, JsonValueKind?> ErrorPayloads => new()
    {
        { """{"privateDetail":"payload-only-marker","nested":{"items":[1,false,null]}}""", JsonValueKind.Object },
        { """[{"value":"payload-only-marker"},[1,true],null]""", JsonValueKind.Array },
        { "\"payload-only-marker\"", JsonValueKind.String },
        { "9007199254740993", JsonValueKind.Number },
        { "1.234567890123456789", JsonValueKind.Number },
        { "true", JsonValueKind.True },
        { "null", JsonValueKind.Null },
        { null, null },
    };

    // The constructor contract also ships in netstandard2.0, exercised by net472.
    [Theory]
    [MemberData(nameof(ErrorPayloads))]
    public void Constructor_Preserves_Data_After_Document_Disposal(string? data, JsonValueKind? kind)
    {
        var inner = new IOException("original cause");
        RemoteRpcException error;
        using (var document = data is null ? null : JsonDocument.Parse(data))
        {
            error = new RemoteRpcException(ErrorMessage, ErrorCode, document?.RootElement, inner);
        }

        Assert.Equal(ErrorCode, error.ErrorCode);
        Assert.Equal(ErrorMessage, error.Message);
        Assert.Same(inner, error.InnerException);
        Assert.DoesNotContain("payload-only-marker", error.ToString());
        Assert.Equal(kind.HasValue, error.ErrorData.HasValue);
        if (kind.HasValue)
        {
            Assert.Equal(kind.Value, error.ErrorData!.Value.ValueKind);
            Assert.Equal(data, error.ErrorData.Value.GetRawText());
        }
    }

    [Fact]
    public void Constructor_Rejects_Undefined_Data()
    {
        Assert.Throws<InvalidOperationException>(() =>
            new RemoteRpcException(ErrorMessage, ErrorCode, default(JsonElement)));
    }

#if NET
    [Theory]
    [InlineData(true, -32800, "Request cancelled", null, true)]
    [InlineData(true, -32800, "Request cancelled; transport completion: cleanup failed", null, false)]
    [InlineData(true, -32800, "Request cancelled", """{"detail":"cleanup failed"}""", false)]
    [InlineData(true, -32800, "Request cancelled", "null", false)]
    [InlineData(false, -32800, "Request cancelled", null, false)]
    [InlineData(true, -32000, "Request cancelled", null, false)]
    [InlineData(true, -32800, "start failed", null, false)]
    public async Task Host_Transport_Start_Preserves_Cancellation_And_Other_Errors(
        bool cancel, int errorCode, string message, string? data, bool cleanCancellation)
    {
        using var cancellation = new CancellationTokenSource();
        var dataMember = data is null ? "" : ",\"data\":" + data;
        await using var server = new FakeCopilotServer("host.transports.start",
            $$"""{"code":{{errorCode}},"message":"{{message}}"{{dataMember}}}""",
            beforeError: () =>
            {
                if (cancel)
                {
                    cancellation.Cancel();
                }
            });
        await using var client = new CopilotClient(new CopilotClientOptions
        {
            Mode = CopilotClientMode.CodingAgent,
            Runtime = RuntimeConnection.ForTcp(server.Host, server.Port)
        });
        await client.StartAsync();
        var start = client.Rpc.Host.Transports.StartAsync(
            Rpc.HostTransportProtocol.JsonRpc, Rpc.HostTransportKind.Tcp, cancellationToken: cancellation.Token);
        if (cleanCancellation)
        {
            var error = await Assert.ThrowsAnyAsync<OperationCanceledException>(() => start.WaitAsync(TimeSpan.FromSeconds(5)));
            Assert.Equal(cancellation.Token, error.CancellationToken);
            Assert.True(start.IsCanceled);
        }
        else
        {
            var error = await Assert.ThrowsAsync<RemoteRpcException>(() => start.WaitAsync(TimeSpan.FromSeconds(5)));
            Assert.Equal(errorCode, error.ErrorCode);
            Assert.Equal(message, error.Message);
            Assert.Equal(data is not null, error.ErrorData.HasValue);
            if (data is not null)
            {
                Assert.Equal(data, error.ErrorData!.Value.GetRawText());
            }
            Assert.True(start.IsFaulted);
        }
        Assert.Equal("pong", (await client.PingAsync().WaitAsync(TimeSpan.FromSeconds(5))).Message);
    }

    [Theory]
    [MemberData(nameof(ErrorPayloads))]
    public async Task Session_Create_Preserves_Remote_Error_And_Data(string? data, JsonValueKind? kind)
    {
        using var timeout = new CancellationTokenSource(TimeSpan.FromSeconds(10));
        var dataMember = data is null ? "" : ",\"data\":" + data;
        await using var server = new FakeCopilotServer("session.create",
            $$"""{"code":{{ErrorCode}},"message":"{{ErrorMessage}}"{{dataMember}}}""");
        RemoteRpcException error;
        await using (var client = new CopilotClient(new CopilotClientOptions { Mode = CopilotClientMode.CodingAgent, Runtime = RuntimeConnection.ForTcp(server.Host, server.Port) }))
        {
            error = await Assert.ThrowsAsync<RemoteRpcException>(() =>
                client.CreateSessionAsync(new CreateSessionOptions(), timeout.Token));

            // Processing a later response ensures the error response document has been disposed.
            var ping = await client.PingAsync(cancellationToken: timeout.Token);
            Assert.Equal("pong", ping.Message);
        }

        Assert.Same(error, error.GetBaseException());
        Assert.Equal(ErrorCode, error.ErrorCode);
        Assert.Equal(ErrorMessage, error.Message);
        Assert.Equal($"Microsoft.Copilot.RemoteRpcException: {ErrorMessage}", error.ToString().Split(Environment.NewLine)[0]);
        Assert.DoesNotContain("payload-only-marker", error.ToString());
        Assert.Equal(kind.HasValue, error.ErrorData.HasValue);
        if (kind.HasValue)
        {
            var payload = error.ErrorData!.Value;
            Assert.Equal(kind.Value, payload.ValueKind);
            Assert.Equal(data, payload.GetRawText());
        }
    }

    [Fact]
    public async Task Decisions_Ask_Maps_Decision_Error_Data_To_DecisionException()
    {
        using var timeout = new CancellationTokenSource(TimeSpan.FromSeconds(10));
        await using var server = new FakeCopilotServer("decisions.ask",
            $$$"""{"code":{{{ErrorCode}}},"message":"{{{ErrorMessage}}}","data":{"kind":"noModel","statusCode":400}}""");
        await using var client = new CopilotClient(new CopilotClientOptions { Mode = CopilotClientMode.CodingAgent, Runtime = RuntimeConnection.ForTcp(server.Host, server.Port) });

        var error = await Assert.ThrowsAsync<DecisionException>(() => client.Decisions.AskAsync(
            new Rpc.DecisionContextText { Text = "context" },
            [new Rpc.DecisionQuestionBoolean { Name = "question", Instructions = "Is it?" }],
            cancellationToken: timeout.Token));

        Assert.Equal(Rpc.DecisionErrorKind.NoModel, error.Kind);
        Assert.Equal(Rpc.DecisionErrorKind.NoModel, error.ErrorData.Kind);
        Assert.Equal(400, error.ErrorData.StatusCode);
        Assert.Equal(ErrorMessage, error.Message);
        Assert.Equal(ErrorCode, Assert.IsType<RemoteRpcException>(error.InnerException).ErrorCode);
    }

    [Fact]
    public async Task Connection_Loss_Is_Not_A_Remote_Error()
    {
        using var timeout = new CancellationTokenSource(TimeSpan.FromSeconds(10));
        await using var server = new FakeCopilotServer("ping", null);
        await using var client = new CopilotClient(new CopilotClientOptions { Mode = CopilotClientMode.CodingAgent, Runtime = RuntimeConnection.ForTcp(server.Host, server.Port) });

        var error = await Assert.ThrowsAsync<IOException>(() => client.PingAsync(cancellationToken: timeout.Token));

        Assert.NotNull(error.InnerException);
        Assert.IsNotType<RemoteRpcException>(error.InnerException);
        Assert.Equal("Communication error with Copilot CLI: The JSON-RPC connection was lost.", error.Message);
    }

    private sealed class FakeCopilotServer : IAsyncDisposable
    {
        private readonly TcpListener _listener = new(IPAddress.Loopback, 0);
        private readonly CancellationTokenSource _cts = new(TimeSpan.FromSeconds(15));
        private readonly Task _serverTask;
        private readonly string _method;
        private readonly string? _error;
        private readonly Action? _beforeError;

        public FakeCopilotServer(string method, string? error, Action? beforeError = null)
        {
            _method = method;
            _error = error;
            _beforeError = beforeError;
            _listener.Start();
            _serverTask = RunAsync();
        }

        public string Host => ((IPEndPoint)_listener.LocalEndpoint).Address.ToString();
        public int Port => ((IPEndPoint)_listener.LocalEndpoint).Port;

        public async ValueTask DisposeAsync()
        {
            using var cancellation = _cts;
            _cts.Cancel();
            try
            {
                await _serverTask.WaitAsync(TimeSpan.FromSeconds(5));
            }
            catch (OperationCanceledException ex) when (ex.CancellationToken == _cts.Token)
            {
                // Canceling a pending accept/read/write is the expected shutdown path.
                return;
            }
            finally
            {
                _listener.Stop();
            }
        }

        private async Task RunAsync()
        {
            using var connection = await _listener.AcceptTcpClientAsync(_cts.Token);
            using var stream = connection.GetStream();
            while (!_cts.IsCancellationRequested)
            {
                using var request = await ReadMessageAsync(stream, _cts.Token);
                if (request is null)
                {
                    return;
                }
                if (!request.RootElement.TryGetProperty("id", out var id))
                {
                    continue;
                }
                var method = request.RootElement.GetProperty("method").GetString();
                string response;
                if (method == _method)
                {
                    if (_error is null)
                    {
                        return;
                    }
                    _beforeError?.Invoke();
                    response = $$"""{"jsonrpc":"2.0","id":{{id.GetRawText()}},"error":{{_error}}}""";
                }
                else
                {
                    var result = method switch
                    {
                        "connect" => """{"ok":true,"protocolVersion":4,"version":"test"}""",
                        "ping" => """{"message":"pong"}""",
                        _ => throw new InvalidOperationException($"Unexpected method: {method}"),
                    };
                    response = $$"""{"jsonrpc":"2.0","id":{{id.GetRawText()}},"result":{{result}}}""";
                }
                var body = Encoding.UTF8.GetBytes(response);
                var header = Encoding.ASCII.GetBytes($"Content-Length: {body.Length}\r\n\r\n");
                await stream.WriteAsync(header, _cts.Token);
                await stream.WriteAsync(body, _cts.Token);
            }
        }

        private static async Task<JsonDocument?> ReadMessageAsync(Stream stream, CancellationToken cancellationToken)
        {
            var header = new List<byte>();
            var buffer = new byte[1];
            while (true)
            {
                if (await stream.ReadAsync(buffer, cancellationToken) == 0)
                {
                    return null;
                }
                header.Add(buffer[0]);
                if (header.Count >= 4 && header[^4] == '\r' && header[^3] == '\n' &&
                    header[^2] == '\r' && header[^1] == '\n')
                {
                    break;
                }
            }
            var length = Encoding.ASCII.GetString([.. header])
                .Split("\r\n", StringSplitOptions.RemoveEmptyEntries)
                .Select(line => line.Split(':', 2))
                .Where(parts => parts[0].Equals("Content-Length", StringComparison.OrdinalIgnoreCase))
                .Select(parts => int.Parse(parts[1].Trim(), CultureInfo.InvariantCulture))
                .Single();
            var body = new byte[length];
            await stream.ReadExactlyAsync(body, cancellationToken);
            return JsonDocument.Parse(body);
        }
    }
#endif
}
