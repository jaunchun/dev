# model-gate

`src/commands/gate.rs`. `gate::run(ctx, &mut model, &task)` is called before any command sends code to a model. It builds the catalog, finds or synthesises the model's info, runs [[fit]], and: stays silent when the worst finding is Info or Ok; prints findings to stderr when not interactive; otherwise prints them and asks **Continue anyway / Use <suggestion> / Cancel**, changing `model` in place if you take the suggestion. Used by [[dev commit]] and [[dev todo]].
