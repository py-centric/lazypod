Process Compliance and Quality Gates
====================================

Every change to Lazypod travels through one deterministic pipeline: local pre-commit hooks mirror the continuous integration gates exactly, so a green laptop means a green pull request. This page is the contract for that pipeline.

Contribution Pipeline
---------------------

.. mermaid::

    flowchart LR
        A[Edit code] --> B[pre-commit hooks]
        B --> C[Atomic conventional commit]
        C --> D[Pull request]
        D --> E[commit-hygiene job]
        D --> F[Rust lint and test jobs]
        D --> G[Sphinx docs gate]
        E --> H[Linear rebase merge]
        F --> H
        G --> H

Commit Discipline
-----------------

Subjects follow Conventional Commits with a closed type vocabulary:

.. code-block:: text

    ^(feat|fix|docs|refactor|test|chore)(\(.+\))?: <imperative summary>

- One logical, compilable change per commit; every commit passes tests on its own.
- Linear history only: rebase feature branches onto ``main``; merge commits are rejected.
- Types outside the closed set are rejected by both the local ``commit-msg`` hook and the CI ``commit-hygiene`` job.

Typography Gate
---------------

Unicode em dashes (U+2014) and en dashes (U+2013) are banned across all tracked files: documentation, source code, docstrings, commit messages, and schemas. Use a hyphen (-), colon (:), or parentheses instead.

The scanner runs in two places:

1. Locally on every staged text file via the ``em-dash-scan`` pre-commit hook.
2. In CI across every file touched by a pull request via the ``commit-hygiene`` job.

Changelog Policy
----------------

User-visible changes append to the ``[Unreleased]`` section of ``CHANGELOG.md`` (Keep a Changelog format) inside the same pull request that introduces them. Release tooling later promotes that section into a dated release heading; published entries are never rewritten retroactively.

Dependency Licensing Inventory
------------------------------

The license table in :doc:`dependencies` is generated, never hand-edited:

1. Add or bump a dependency in the relevant ``Cargo.toml``.
2. Refresh the lockfile (a build or ``cargo update -p <crate>``).
3. Run ``task licenses:generate``, then commit the regenerated ``docs/generated/dependency-licenses.md`` alongside the manifest change.

Versions in the table always come from ``Cargo.lock``, so the published notice matches the shipped binary exactly; loose-range drift from the old hand-maintained tables is structurally eliminated.

Continuous Integration Jobs
---------------------------

.. list-table::
   :widths: 24 76
   :header-rows: 1

   * - Job
     - Gate
   * - ``quality``
     - ``cargo fmt --check``, pedantic clippy with warnings denied, and ``cargo audit`` against the advisory database.
   * - ``test``
     - Workspace tests across the default-feature and opt-in ``actions`` feature matrix.
   * - ``coverage``
     - Advisory server security-module coverage trend until thresholds are tuned.
   * - ``commit-hygiene``
     - Pull-request range scan enforcing conventional subjects and the dash typography ban on all changed files.
   * - ``docs``
     - Sphinx portal build with ``-W``: any warning fails the build; HTML is uploaded as an artifact.

Local Hook Installation
-----------------------

Run once per clone:

.. code-block:: bash

    pre-commit install

Then every ``git commit`` executes formatting checks, pedantic clippy, the dash scanner, and the subject validator before the commit is created. To audit the whole tree on demand:

.. code-block:: bash

    pre-commit run --all-files
