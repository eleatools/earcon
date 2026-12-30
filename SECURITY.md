# Security

## Reporting a vulnerability

Please report it privately through [GitHub's vulnerability reporting](https://github.com/eleatools/earcon/security/advisories/new), not in a public issue. Include the version, what happens, and the smallest code that shows it.

Fixes are made for the latest published version.

## Scope

earcon turns recipes into audio samples in memory. It has no dependencies and no unsafe code, and it does not access files, the network or audio devices.

Any recipe, whatever its numbers, should render without a panic and give samples between -1 and 1. A case that breaks this is a bug worth reporting.

Rendering time and memory grow with the number of layers in a recipe and their length. An app that builds recipes from untrusted input should limit both.
