import os
import sys

project = "Lazypod"
copyright = "2026, PyCentric and Lazypod Contributors"
author = "PyCentric & Lazypod Contributors"
release = "0.1.0"

extensions = [
    "sphinx.ext.autodoc",
    "sphinx.ext.viewcode",
    "sphinx.ext.githubpages",
    "sphinxcontrib.mermaid",
    "myst_parser",
]

# Render mermaid blocks as raw sources for client-side JS rendering:
# keeps the -W build hermetic (no mermaid-cli / node dependency in CI).
mermaid_output_format = "raw"

# myst_parser: renders included Markdown fragments such as the
# generated license inventory (docs/generated/dependency-licenses.md).

templates_path = []  # keep empty; no custom Jinja templates are shipped

# Internal working documents (ADRs, audit reports, migration plans) ship
# as plain Markdown for repository readers but stay out of the published
# portal: none of them are reachable from the root toctree, which the
# zero-warning (-W) CI gate would otherwise reject as orphans.
exclude_patterns = [
    "_build",
    "Thumbs.db",
    ".DS_Store",
    "architecture/decisions/**",
    "project/**",
]

html_theme = "alabaster"
html_static_path = ["_static"]
