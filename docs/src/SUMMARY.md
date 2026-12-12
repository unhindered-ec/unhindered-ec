# Summary

[Introduction]() (MVP)

- Who & what of the project
- Relationship to rustdoc API
- Outline paths through this

# Start Here

- [Installation]() (MVP)
- [Quickstart: Run `count_ones`]()
  - MVP
  - Clone, run, tweak CLI flags
- [Using `unhindered-ec` in Your Own Project]()
  - Create your own project
  - Set up dependency on `unhindered-ec`
  - Build super-simple example (e.g., count ones)
  - This will presumably be how people will turn things in
- [Repository Tour]() (MVP; crates and examples)
- [Reading `unhindered-ec` Rust]()
  - MVP
  - Probably want to link to things like _The Rust Book_ and Rustlings
  - **KEEP THIS SIMPLE** (we're not re-writing _The Rust Book_)
  - Traits and trait bounds
  - `?` operator
  - Clone & borrowing; ownership
  - Generics
- [Common Compiler Pitfalls]()
  - MVP
  - Try to keep this simple
  - How to debug trait bound errors
  - Maybe something on ownership?

# Core Concepts

- [Evolutionary Computation Overview]()
  - MVP
  - Keep it short; we're not rewriting an EC text
  - Link to _Field Guide_, and _Metaheuristics_
  - Basics of GA vs GP
  - Selection and variation (not random search)
- [The Core Pipeline]()
  - MVP
  - genome -> individual -> population -> generation
  - (Most of that is stable, although "generation" is kind of messed up; might want to acknowledge that)
- [Scoring and `TestResults`]()
  - MVP
  - Explain (briefly) why we might want more than just a single number ("fitness"); basically point to next section on selection
- [Selection]()
  - MVP
  - error-vector and lexicase vs. aggregate fitness.
  - Brief list of supported selectors
- [Variation]()
  - MVP
  - Mutation vs. recombination
  - Brief list of mutation and recombination operators
- [Reproducibility, Seeds, and Repeated Trials]()
  - MVP
  - Keep this short
  - Runs are stochastic
    - In theory you could make them deterministic, but our framework design doesn't really support that, especially if you use parallel evaluation.
  - One run tells us nothing (except what it evolved)
  - Need multiple runs and appropriate statistics

# Hands On: Evolving bitstrings (MVP)

This will go over creating your own project outside the framework.

- [Guided: `count_ones` from Scratch]() (MVP)
- [Practice: Custom Fitness Functions]() (MVP)
  - Start with simple aggregate count of ones
  - Then switch to vectors
  - Compare success rates of the two approaches
- [Guided: Radial Sinc function]() (MVP)
  - $f(x, y) = \max(0, 12-(x-1)^2-(y-1)^2, 20-2(x-6)^2-2(y-6)^2)$
  - $f(x, y) = 1, \textrm{if}\ r < \epsilon, \sin(r)/r, \textrm{otherwise}$
    - Here $r$ is distance from $(x, y)$ to some target point $(x_0, y_0)$.
  - Want something with optima we can get trapped on
  - First is really simple (assumes 3 bits for each variable), but can be made more complex
  - Second is less "deceptive", but can handle essentially arbitary numbers of bits.
- [Practice: Tune and Compare Runs]() (MVP)
  - What impact do things like population size and number of generations have?
  - What about one-point crossover vs. uniform XO?

# Hands On: Evolving Push Programs

This will go over creating your own project outside the framework.

- [Push Language Primer]() (necessary by mid-semester, but not immediately)
  - [Overview of Push]()
    - Stacks, types, programs as data that can be manipulated
  - [Types and Stacks]()
    - bool, int, float, hopefully char, String, and maybe Vector
  - [The Plushy Genome]()
    - How we convert linear representation to nested/tree representation
  - [The Interpreter and Instructions]()
    - Skipping instructions when stacks are empty
    - Semi-weird things like conditionals
  - [Error Behavior in Push]()
    - Fatal vs. recoverable
- [PushGP Overview]()
  - [Guided: Your First PushGP Run]()
    - Run something like Median
    - Compare results using `IntClamp` vs. without it
  - [Guided: Reading and Interpreting Programs]()
    - Median solutions are typically pretty readable, both with and without `IntClamp`.
    - Maybe do one of the symbolic regression examples
  - [Practice: Build a `PushState`]()
    - This is a separate project outside of the framework
    - Show them the `.builder()` tools and how to use the annotations
  - [Practice: Extend the Experiment]()
    - Be nice to invent a simple little type, like maybe an interval type where they evolve
      the width of the intersection of two intervals. The new instructions:
      - `MakeInterval` (top two ints -> Interval, orders them appropriately)
      - `Width` (Interval -> int)
      - `Intersect` (Interval, Interval -> Interval)
      - That's all we need, but we could also provide a few others
      - `Start` (Interval -> int, pushes left boundary on int stack)
      - `End` (Interval -> int, pushes right boundary on int stack)
      - `Contains` (Interval and int -> bool)
      - `Overlaps` (Interval, Interval -> bool)
    - An simpler alternative would be a `Heading` (compass directions) as the new
      type (North, South, East, West) and instructions like `TurnLeft`, `TurnRight`
      `Opposite`, and `Eq`. They then get a char (`L`, `R`, `B`, or `F`) and a heading
      and return the new heading.

# Recipes (How-To)

- [Define a Custom Genome]()
  - Probably not – this gets pretty complicated
- [Write a Scorer]() (MVP)
- [Choose and Configure a Selector]() (MVP)
- [Choose and Configure Mutation and Recombination]() (MVP)
- [Assemble and Run a `Generation`]()
  - Not clear how we handle this, especially since `Generation` may go away.
- [Run an Experiment via Examples and CLI]()
  - Show how to collect data and compare results for two or three approaches.
  - In some sense this is more about Doing Good Science than about `unhindered-ec`,
    and thus might belong in the other course materials rather than here.
- [Inspect or Log a Run]()
  - This is important, but we don't have great tooling here yet.
- [Troubleshoot Stalled or Misbehaving Runs]()
  - Not entirely sure what we'd say here; we might drop this?
- [Build a `PushState` and Training Data]()
  - If we don't get to this, hopefully the Push examples above will do for now.
- [Add Custom Push Instructions or Stacks]()
  - Ditto.

# Architecture & Deep Dives

All of this would be nice, but I doubt it happens before class starts, so maybe we
just remove it. Also, there are things here that could change down the road (operators,
errors), so we don't want to devote too much time to documenting them now.

- [Crate Map and Workspace Architecture]()
- [Operators and Wrapper Types]()
- [Distributions and Sampling]()
- [The General Error Model]()
- [Parallelism with Rayon]()

# Reference

Again, all of this would be nice, but I doubt it happens before class starts, so maybe we
just remove it. Also, there are things here that could change down the road (operators,
errors), so we don't want to devote too much time to documenting them now.

- [Genomes]()
- [Selectors]()
- [Mutators]()
- [Recombinators]()
- [Scorers and `TestResults`]()
- [Feature Flags]()
- [Push Stack Types]()
- [Push Instructions]()
- [Full API Documentation (`rustdoc`)]()

# Appendices

Probably not doing any of this before the semester starts either.

- [Index to Examples]()
- [Contributing]()
- [Coming from Clojush, Propeller, or PyshGP]()
- [Further Reading]()
