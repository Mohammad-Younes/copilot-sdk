# Decision models

Decision models answer short, structured questions about a piece of context: yes/no, pick one of several options, or a rating on a scale. They return normalized probabilities instead of free text, so you can classify, route, or score a request before any session exists.

> [!WARNING]
> Decision models are experimental. The API may change or be removed in future SDK or CLI releases.

Decision models are separate from conversation models. They cannot run a session, so `listModels()` does not return them. Use `listDecisionModels()` to discover them and `decisions.ask()` to call them. Each SDK uses its own naming, such as `list_decision_models()` in Python and `ListDecisionModelsAsync()` in .NET.

## List decision models

`listDecisionModels()` returns the decision models available to the signed-in account. Each entry has:

* **`id`**: the model ID to pass as `model` to `decisions.ask()`
* **`name`**: the display name
* **`isDefault`**: whether `decisions.ask()` uses this model when `model` is omitted
* **`limits`**: the request limits callers can rely on
* **`supportsRefusals`**: whether the model can refuse individual questions

The list is empty when the account has no decision models or the decisions feature is disabled. Like `listModels()`, the result is cached until the client disconnects.

## Ask questions

A request has one shared context and one or more named questions. Each question has a kind:

* **`boolean`**: a yes/no question. The answer's `probability` is the probability that the answer is yes.
* **`choice`**: pick one of `options`. The answer's `value` is the most probable option, with `probabilities` for every option.
* **`score`**: a rating on `levels`, listed from lowest to highest. The answer's `level` is the most probable level and `score` is the expected level position.

Answers come back in question order and carry the question's `name`. A model that supports refusals can answer a question with kind `refused`.

This example lists the decision models, then asks one question of each kind using the default model:

<details open>
<summary><strong>TypeScript</strong></summary>

<!-- docs-validate: strict -->
```typescript
import { CopilotClient, DecisionError } from "@microsoft/copilot-sdk";

const client = new CopilotClient({ mode: "coding-agent" });
await client.start();

const models = await client.listDecisionModels();
const model = models.find((m) => m.isDefault)?.id;

try {
  const result = await client.decisions.ask({
    model,
    context: { kind: "text", text: "The settings editor drops focus after saving." },
    questions: [
      { kind: "boolean", name: "isBug", instructions: "Is this a bug report?" },
      {
        kind: "choice",
        name: "area",
        instructions: "Which area is this about?",
        options: [{ value: "build" }, { value: "editor", description: "The editor and its UI" }],
      },
      {
        kind: "score",
        name: "severity",
        instructions: "How severe is the problem?",
        levels: [{ label: "Low" }, { label: "Medium" }, { label: "High" }],
      },
    ],
  });
  for (const answer of result.answers) {
    switch (answer.kind) {
      case "boolean":
        console.log(`${answer.name}: ${answer.probability}`);
        break;
      case "choice":
        console.log(`${answer.name}: ${answer.value} (confidence ${answer.confidence})`);
        break;
      case "score":
        console.log(`${answer.name}: ${answer.level} (score ${answer.score})`);
        break;
      case "refused":
        console.log(`${answer.name}: refused`);
        break;
    }
  }
} catch (error) {
  if (error instanceof DecisionError && error.kind === "rateLimited") {
    const delay = error.data.retryAfterMs;
    console.log(delay === undefined ? "Rate limited" : `Rate limited; retry after ${delay} ms`);
  } else {
    throw error;
  }
}
```

</details>

<details>
<summary><strong>Python</strong></summary>

<!-- docs-validate: wrap-async -->
```python
from copilot import (
    CopilotClient,
    DecisionAnswerKind,
    DecisionContext,
    DecisionContextKind,
    DecisionError,
    DecisionErrorKind,
    DecisionLevel,
    DecisionOption,
    DecisionQuestion,
    DecisionQuestionKind,
    DecisionsAskRequest,
)

client = CopilotClient(mode="coding-agent")
await client.start()

models = await client.list_decision_models()
model = next((m.id for m in models if m.is_default), None)

try:
    result = await client.decisions.ask(
        DecisionsAskRequest(
            model=model,
            context=DecisionContext(
                kind=DecisionContextKind.TEXT,
                text="The settings editor drops focus after saving.",
            ),
            questions=[
                DecisionQuestion(
                    kind=DecisionQuestionKind.BOOLEAN,
                    name="is_bug",
                    instructions="Is this a bug report?",
                ),
                DecisionQuestion(
                    kind=DecisionQuestionKind.CHOICE,
                    name="area",
                    instructions="Which area is this about?",
                    options=[
                        DecisionOption(value="build"),
                        DecisionOption(value="editor", description="The editor and its UI"),
                    ],
                ),
                DecisionQuestion(
                    kind=DecisionQuestionKind.SCORE,
                    name="severity",
                    instructions="How severe is the problem?",
                    levels=[DecisionLevel(label=label) for label in ("Low", "Medium", "High")],
                ),
            ],
        )
    )
    for answer in result.answers:
        if answer.kind == DecisionAnswerKind.BOOLEAN:
            print(f"{answer.name}: {answer.probability}")
        elif answer.kind == DecisionAnswerKind.CHOICE:
            print(f"{answer.name}: {answer.value} (confidence {answer.confidence})")
        elif answer.kind == DecisionAnswerKind.SCORE:
            print(f"{answer.name}: {answer.level} (score {answer.score})")
        else:
            print(f"{answer.name}: refused")
except DecisionError as error:
    if error.kind != DecisionErrorKind.RATE_LIMITED:
        raise
    delay = error.data.retry_after_ms
    print("Rate limited" if delay is None else f"Rate limited; retry after {delay} ms")
```

</details>

<details>
<summary><strong>Go</strong></summary>

<!-- docs-validate: hidden -->
```go
package main

import (
	"context"
	"errors"
	"fmt"

	copilot "github.com/microsoft/copilot-sdk/go/v2"
	"github.com/microsoft/copilot-sdk/go/v2/rpc"
)

func main() {}

func ask(ctx context.Context, client *copilot.Client) error {
models, err := client.ListDecisionModels(ctx)
if err != nil {
    return err
}
var model *string
for _, m := range models {
    if m.IsDefault {
        model = copilot.String(m.ID)
    }
}

result, err := client.Decisions().Ask(ctx, &rpc.DecisionsAskRequest{
    Model:   model,
    Context: rpc.DecisionContextText{Text: "The settings editor drops focus after saving."},
    Questions: []rpc.DecisionQuestion{
        rpc.DecisionQuestionBoolean{Name: "isBug", Instructions: "Is this a bug report?"},
        rpc.DecisionQuestionChoice{
            Name:         "area",
            Instructions: "Which area is this about?",
            Options: []rpc.DecisionOption{
                {Value: "build"},
                {Value: "editor", Description: copilot.String("The editor and its UI")},
            },
        },
        rpc.DecisionQuestionScore{
            Name:         "severity",
            Instructions: "How severe is the problem?",
            Levels:       []rpc.DecisionLevel{{Label: "Low"}, {Label: "Medium"}, {Label: "High"}},
        },
    },
})
var decisionErr *copilot.DecisionError
if errors.As(err, &decisionErr) && decisionErr.Kind == rpc.DecisionErrorKindRateLimited {
    if delay := decisionErr.Data.RetryAfterMs; delay != nil {
        fmt.Printf("Rate limited; retry after %d ms\n", *delay)
    } else {
        fmt.Println("Rate limited")
    }
    return nil
}
if err != nil {
    return err
}
for _, answer := range result.Answers {
    switch a := answer.(type) {
    case *rpc.DecisionAnswerBoolean:
        fmt.Printf("%s: %.2f\n", a.Name, a.Probability)
    case *rpc.DecisionAnswerChoice:
        fmt.Printf("%s: %s (confidence %.2f)\n", a.Name, a.Value, a.Confidence)
    case *rpc.DecisionAnswerScore:
        fmt.Printf("%s: %s (score %.2f)\n", a.Name, a.Level, a.Score)
    case *rpc.DecisionAnswerRefused:
        fmt.Printf("%s: refused\n", a.Name)
    }
}
	return nil
}
```
<!-- /docs-validate: hidden -->

```go
models, err := client.ListDecisionModels(ctx)
if err != nil {
    return err
}
var model *string
for _, m := range models {
    if m.IsDefault {
        model = copilot.String(m.ID)
    }
}

result, err := client.Decisions().Ask(ctx, &rpc.DecisionsAskRequest{
    Model:   model,
    Context: rpc.DecisionContextText{Text: "The settings editor drops focus after saving."},
    Questions: []rpc.DecisionQuestion{
        rpc.DecisionQuestionBoolean{Name: "isBug", Instructions: "Is this a bug report?"},
        rpc.DecisionQuestionChoice{
            Name:         "area",
            Instructions: "Which area is this about?",
            Options: []rpc.DecisionOption{
                {Value: "build"},
                {Value: "editor", Description: copilot.String("The editor and its UI")},
            },
        },
        rpc.DecisionQuestionScore{
            Name:         "severity",
            Instructions: "How severe is the problem?",
            Levels:       []rpc.DecisionLevel{{Label: "Low"}, {Label: "Medium"}, {Label: "High"}},
        },
    },
})
var decisionErr *copilot.DecisionError
if errors.As(err, &decisionErr) && decisionErr.Kind == rpc.DecisionErrorKindRateLimited {
    if delay := decisionErr.Data.RetryAfterMs; delay != nil {
        fmt.Printf("Rate limited; retry after %d ms\n", *delay)
    } else {
        fmt.Println("Rate limited")
    }
    return nil
}
if err != nil {
    return err
}
for _, answer := range result.Answers {
    switch a := answer.(type) {
    case *rpc.DecisionAnswerBoolean:
        fmt.Printf("%s: %.2f\n", a.Name, a.Probability)
    case *rpc.DecisionAnswerChoice:
        fmt.Printf("%s: %s (confidence %.2f)\n", a.Name, a.Value, a.Confidence)
    case *rpc.DecisionAnswerScore:
        fmt.Printf("%s: %s (score %.2f)\n", a.Name, a.Level, a.Score)
    case *rpc.DecisionAnswerRefused:
        fmt.Printf("%s: refused\n", a.Name)
    }
}
```

</details>

<details>
<summary><strong>.NET</strong></summary>

```csharp
#pragma warning disable MCPSDK001 // Decision models are experimental.
using Microsoft.Copilot;
using Microsoft.Copilot.Rpc;

await using var client = new CopilotClient(new CopilotClientOptions
{
    Mode = CopilotClientMode.CodingAgent,
});
await client.StartAsync();

var models = await client.ListDecisionModelsAsync();
var model = models.FirstOrDefault(m => m.IsDefault)?.Id;

try
{
    var result = await client.Decisions.AskAsync(
        new DecisionContextText { Text = "The settings editor drops focus after saving." },
        [
            new DecisionQuestionBoolean { Name = "isBug", Instructions = "Is this a bug report?" },
            new DecisionQuestionChoice
            {
                Name = "area",
                Instructions = "Which area is this about?",
                Options =
                [
                    new DecisionOption { Value = "build" },
                    new DecisionOption { Value = "editor", Description = "The editor and its UI" },
                ],
            },
            new DecisionQuestionScore
            {
                Name = "severity",
                Instructions = "How severe is the problem?",
                Levels =
                [
                    new DecisionLevel { Label = "Low" },
                    new DecisionLevel { Label = "Medium" },
                    new DecisionLevel { Label = "High" },
                ],
            },
        ],
        model: model);

    foreach (var answer in result.Answers)
    {
        switch (answer)
        {
            case DecisionAnswerBoolean boolean:
                Console.WriteLine($"{boolean.Name}: {boolean.Probability}");
                break;
            case DecisionAnswerChoice choice:
                Console.WriteLine($"{choice.Name}: {choice.Value} (confidence {choice.Confidence})");
                break;
            case DecisionAnswerScore score:
                Console.WriteLine($"{score.Name}: {score.Level} (score {score.Score})");
                break;
            case DecisionAnswerRefused refused:
                Console.WriteLine($"{refused.Name}: refused");
                break;
        }
    }
}
catch (DecisionException ex) when (ex.Kind == DecisionErrorKind.RateLimited)
{
    Console.WriteLine(ex.ErrorData.RetryAfterMs is { } delay ? $"Rate limited; retry after {delay} ms" : "Rate limited");
}
```

</details>

<details>
<summary><strong>Java</strong></summary>

```java
import com.microsoft.copilot.CopilotClient;
import com.microsoft.copilot.DecisionException;
import com.microsoft.copilot.generated.rpc.DecisionErrorKind;
import com.microsoft.copilot.generated.rpc.DecisionModelInfo;
import com.microsoft.copilot.generated.rpc.DecisionsAskParams;
import com.microsoft.copilot.rpc.*;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ExecutionException;

var client = new CopilotClient(new CopilotClientOptions().setMode(CopilotClientMode.CODING_AGENT));
client.start().get();

var models = client.listDecisionModels().get();
String model = models.stream()
        .filter(m -> Boolean.TRUE.equals(m.isDefault()))
        .map(DecisionModelInfo::id)
        .findFirst()
        .orElse(null);

var params = DecisionsAskParams.builder()
        .model(model)
        .context(Map.of("kind", "text", "text", "The settings editor drops focus after saving."))
        .questions(List.of(
                Map.of("kind", "boolean", "name", "isBug", "instructions", "Is this a bug report?"),
                Map.of("kind", "choice", "name", "area", "instructions", "Which area is this about?",
                        "options", List.of(Map.of("value", "build"),
                                Map.of("value", "editor", "description", "The editor and its UI"))),
                Map.of("kind", "score", "name", "severity", "instructions", "How severe is the problem?",
                        "levels", List.of(Map.of("label", "Low"), Map.of("label", "Medium"),
                                Map.of("label", "High")))))
        .build();

try {
    var result = client.getDecisions().ask(params).get();
    for (Object answer : result.answers()) {
        System.out.println(answer);
    }
} catch (ExecutionException e) {
    if (e.getCause() instanceof DecisionException error && DecisionErrorKind.RATELIMITED.equals(error.getKind())) {
        Long delay = error.getData().retryAfterMs();
        System.out.println(delay == null ? "Rate limited" : "Rate limited; retry after " + delay + " ms");
    } else {
        throw e;
    }
}
```

</details>

<details>
<summary><strong>Rust</strong></summary>

```rust
use copilot_sdk::rpc::{
    DecisionAnswer, DecisionContext, DecisionContextText, DecisionErrorKind, DecisionLevel,
    DecisionOption, DecisionQuestion, DecisionQuestionBoolean, DecisionQuestionChoice,
    DecisionQuestionScore, DecisionsAskRequest,
};

let models = client.list_decision_models().await?;
let model = models.iter().find(|m| m.is_default).map(|m| m.id.clone());

let request = DecisionsAskRequest {
    model,
    context: DecisionContext::Text(DecisionContextText {
        text: "The settings editor drops focus after saving.".into(),
        ..Default::default()
    }),
    questions: vec![
        DecisionQuestion::Boolean(DecisionQuestionBoolean {
            name: "is_bug".into(),
            instructions: "Is this a bug report?".into(),
            ..Default::default()
        }),
        DecisionQuestion::Choice(DecisionQuestionChoice {
            name: "area".into(),
            instructions: "Which area is this about?".into(),
            options: vec![
                DecisionOption { value: "build".into(), description: None },
                DecisionOption {
                    value: "editor".into(),
                    description: Some("The editor and its UI".into()),
                },
            ],
            ..Default::default()
        }),
        DecisionQuestion::Score(DecisionQuestionScore {
            name: "severity".into(),
            instructions: "How severe is the problem?".into(),
            levels: ["Low", "Medium", "High"]
                .map(|label| DecisionLevel { label: label.into(), description: None })
                .to_vec(),
            ..Default::default()
        }),
    ],
    git_hub_token: None,
    purpose: None,
    selection_id: None,
    timeout_ms: None,
};

match client.decisions().ask(request).await {
    Ok(result) => {
        for answer in result.answers {
            match answer {
                DecisionAnswer::Boolean(a) => println!("{}: {}", a.name, a.probability),
                DecisionAnswer::Choice(a) => {
                    println!("{}: {} (confidence {})", a.name, a.value, a.confidence)
                }
                DecisionAnswer::Score(a) => println!("{}: {} (score {})", a.name, a.level, a.score),
                DecisionAnswer::Refused(a) => println!("{}: refused", a.name),
            }
        }
    }
    Err(err) => match err.decision_error() {
        Some(decision) if decision.kind() == &DecisionErrorKind::RateLimited => {
            match decision.data().retry_after_ms {
                Some(delay) => println!("Rate limited; retry after {delay} ms"),
                None => println!("Rate limited"),
            }
        }
        _ => return Err(err.into()),
    },
}
```

</details>

> [!NOTE]
> **(Java)** The generated Java types represent `context`, `questions`, and `answers` as JSON-shaped maps and lists.

## Handle errors

A failed request raises a decision error whose `kind` says why:

| Kind | Meaning |
|---|---|
| `notEnabled` | The decisions feature is disabled for this runtime. |
| `noModel` | No usable decision model: unknown ID, not entitled, or rejected by the backend. |
| `unauthenticated` | No account, or the backend rejected its credential. |
| `invalidRequest` | The request is malformed or breaks a limit other than size. The error lists each violation. |
| `tooLarge` | The request is over a size limit. |
| `upstreamProtocol` | The backend answered with something that breaks the answer rules. |
| `rateLimited` | The backend is rate limiting this account. The error includes the retry delay when known. |
| `timeout` | The deadline passed. The default deadline is 5 seconds; set `timeoutMs` to change it. |
| `unavailable` | The backend could not be reached or failed. |
| `overloaded` | Too many decision requests are already running or waiting on this connection. |
