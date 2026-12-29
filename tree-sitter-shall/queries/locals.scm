; Scopes and names, for editors that highlight or rename by reference.

(requirement) @local.scope
(definition) @local.scope
(match_arm) @local.scope
(property) @local.scope
(let_expression) @local.scope

(parameter name: (identifier) @local.definition)
(let_expression name: (identifier) @local.definition)
(pattern_name) @local.definition

(identifier) @local.reference
