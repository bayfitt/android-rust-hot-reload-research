# Hot reload for native Rust on Android

Reviewed 17 December 2026. This report evaluates how to edit Android ARM64 app
behavior while preserving state and avoiding repeated APK installs. It covers
Dioxus/Subsecond, a versioned native library, and a fixed Rust host with `wgpu`,
WGSL, and HVM2/Bend interaction nets.

For an app that also embeds its transport, see the companion
[review of Rust peer-to-peer networking for Android](android-p2p-networking.md).

**Conclusion.** For an existing Android app with Rust JNI and WebView, keep
its Android and media shell. Reload UI assets during development and prove
Subsecond in a small, isolated ARM64 debug app before integrating it at a
stable Rust call boundary. Use WGSL hot swaps for visual or compute kernels.
Keep HVM2/Bend outside the live audio/video path unless a separate mobile
prototype demonstrates an actual advantage.

## What an APK-free edit means

Install a compatible debug APK once. After that, supported changes can
reach the running process as Rust machine code, shader text, or program
data. Each route changes a different part of the app. The release build
should use its ordinary packaged code and resources. Changes to the Android
manifest, permissions, dependencies, or the host's executable layout can
still require a new package.

| Approach | What changes in place | State boundary | Evidence |
| --- | --- | --- | --- |
| Dioxus/Subsecond | Supported Rust functions and Dioxus development assets | State with a compatible layout | Official Android implementation. No Android performance or patch run in this study |
| Versioned `cdylib` | Compiled ARM64 plugin functions | Versioned C ABI with host-owned state | Feasible design using documented Android loading APIs. No device run in this study |
| `wgpu` and WGSL | A validated compute or render pipeline | Existing compatible buffers and bind groups | Executed the compute swap and invalid-binding rollback on Linux Vulkan |
| HVM2/Bend | Program graphs selected for new evaluation | Explicitly versioned inputs and outputs | Runtime and literature reviewed. No Android graph hot-swap or performance result |

## Compiled Rust hot-patching

Dioxus 0.7.12 provides experimental Android hot-patching through
`dx serve --android --hotpatch`. The first development build installs an APK.
Subsequent supported edits compile patch code. The Android loader uses a
memory-backed file and `android_dlopen_ext`, and Subsecond changes which
function address its jump table dispatches to. ARM64 patch bodies execute as
native instructions. There is still indirection at patchable call sites,
and this study did not measure device performance. The tagged implementation
gates the ordinary Subsecond call wrapper on debug assertions.
[Dioxus release](https://github.com/DioxusLabs/dioxus/releases/tag/v0.7.12) ·
[CLI flags](https://github.com/DioxusLabs/dioxus/blob/v0.7.12/packages/cli/src/cli/serve.rs) ·
[Subsecond implementation](https://github.com/DioxusLabs/dioxus/blob/v0.7.12/packages/subsecond/subsecond/src/lib.rs)

Keep live state shapes fixed across a patch. Subsecond documents limits around
dependency crates, type layout and alignment, static initializers, thread-local
state, and destructors for newly added globals. The Dioxus Android template
uses its own Wry activity. An existing Java/WebView + JNI project can evaluate
the custom `connect_subsecond` entry point, but it still needs instrumented
calls and the matching patch build and delivery pipeline. The development
connection belongs on loopback or a controlled ADB tunnel.
[Hot-reload guide](https://dioxuslabs.com/learn/0.7/essentials/ui/hotreload/) ·
[Android activity template](https://github.com/DioxusLabs/dioxus/blob/v0.7.12/packages/cli/assets/android/MainActivity.kt.hbs) ·
[Custom devtools entry point](https://github.com/DioxusLabs/dioxus/blob/v0.7.12/packages/devtools/src/lib.rs)

A custom `cdylib` can use a versioned C entry point that returns a
`#[repr(C)]` table of function pointers. Keep window, recorder, transport
threads, and persistent state in the host. Exchange opaque handles and
versioned, explicitly owned structures across the ABI. Swap tables at a
safe boundary after validating the replacement, and retain the old library
until no thread, callback, or data pointer can refer to it. A later state
schema still needs compatibility logic or migration. Load trusted debug
artifacts from app-owned storage and validate them before loading. Android's
API 34 dynamic-loading guidance documents writing through an already-open
descriptor while the file is read-only. It illustrates managed code loading.
Validate native linker namespace and loading behavior separately on the
actual Android release and target SDK.
[Android dynamic-code loading guidance](https://developer.android.com/about/versions/14/behavior-changes-14#safer-dynamic-code-loading) ·
[Android linker namespaces](https://source.android.com/docs/core/architecture/partitions/linker-namespace) ·
[NDK dynamic loading interface](https://developer.android.com/ndk/reference/group/libdl)

WaterUI is a Rust UI alternative with an Android backend. Its upstream README
does not establish the specific live ARM64 patch workflow, so it remains an
option to verify if choosing a new UI shell for other reasons.
[WaterUI upstream](https://github.com/water-rs/waterui)

## A fixed Rust host and replaceable WGSL

A `NativeActivity` host can own its Android window, the Vulkan surface,
persistent buffers, and a linear arena. A separate shader module can implement
layout math, signed distance fields, glyph-quad effects, or compute kernels.
Compile a candidate pipeline off the frame submission path. Validate it
against an explicit layout, keep the last working handle on failure, and pick
the new handle for a subsequent frame after successful creation. A new
pipeline does not require re-creating compatible buffers.
[NativeActivity NDK interface](https://developer.android.com/ndk/reference/group/native-activity) ·
[wgpu platform support](https://github.com/gfx-rs/wgpu#supported-platforms) ·
[wgpu compute pipeline descriptor](https://docs.rs/wgpu/31.0.1/wgpu/struct.ComputePipelineDescriptor.html)

Matching `@group` and `@binding` numbers is only one part of the contract.
Binding types, access modes, sizes, offsets, alignment, array strides, and
expected meanings also need to agree with the host. A render pipeline has
additional attachment, vertex, and sample-count constraints. WGSL compilation
and Vulkan pipeline creation have variable costs. No single-frame deadline
was demonstrated. Embedding shader text in a release makes it immutable at
runtime from the developer's point of view, but shader and driver compilation
may still take place when a pipeline is created.
[WGSL host-shareable memory layout](https://www.w3.org/TR/WGSL/#memory-layout) ·
[WebGPU pipeline creation](https://www.w3.org/TR/webgpu/#pipelines) ·
[Vulkan pipelines](https://docs.vulkan.org/spec/latest/chapters/pipelines.html)

### Reproduced experiment

`cargo run --locked` executes three compute dispatches against one storage
buffer and one bind group. The initial shader adds one, a compatible
replacement adds ten, and an incompatible binding is rejected. The retained
pipeline then adds ten again. The same buffer reads **1, 11, 21**. The
run used `wgpu` 31.0.1 and Rust 1.99.1 on Linux Vulkan with the llvmpipe
software adapter. This establishes state preservation and rejection behavior
for a compatible compute-pipeline swap. Android swapchain behavior, Adreno and
Mali performance, and a frame-time budget remain device-test questions.
[Captured output](evidence/wgsl-pipeline-swap.txt) ·
[Pinned wgpu release](https://github.com/gfx-rs/wgpu/releases/tag/v31.0.1)

## HVM2 and Bend interaction nets

The proposed architecture treats state-transition and planner logic as
loadable program graphs. The inspected HVM2 revision stores each port in a
32-bit word with a three-bit tag and a 29-bit payload. An active pair packs two
ports into a 64-bit word. The evaluator dispatches eight opcodes through a
fixed tag-pair table. The paper describes ten named schemas because the
arithmetic and switch opcodes each cover two cases. Its representation and
atomic linking support graph reduction, while the choice of rewrite remains
in the evaluator. The CLI requests capacities of 2^29 nodes and 2^29 variables,
about 6 GiB combined at the documented slot sizes before redex storage. A
mobile embedding needs explicit capacities and an evaluation budget.
[HVM2 implementation at 6542760](https://github.com/HigherOrderCO/HVM2/blob/654276018084b8f44a22b562dd68ab18583bfb5b/src/hvm.rs) ·
[HVM2 CLI](https://github.com/HigherOrderCO/HVM2/blob/654276018084b8f44a22b562dd68ab18583bfb5b/src/main.rs) ·
[HVM2 technical report](https://github.com/HigherOrderCO/HVM2/blob/main/paper/HVM2.typst)

HVM2's Rust CLI evaluator runs on one worker. The C backend uses pthreads
and the upstream README recommends generating C for production. The HVM2
GPU backend targets NVIDIA CUDA, which makes Android Vulkan a separate port.
The report discusses strict evaluation, reference expansion, and constraints
around duplication. Static references name definitions in a program book,
which is distinct from the evaluator's interaction table. [HVM2 project](https://github.com/HigherOrderCO/HVM2) ·
[C evaluator](https://github.com/HigherOrderCO/HVM2/blob/654276018084b8f44a22b562dd68ab18583bfb5b/src/hvm.c)

Bend 1 is the Rust frontend associated with HVM2. Bend 2 v2.0.41, released
10 December 2026, is a newer and distinct language implementation with C,
Metal, CUDA, and JavaScript targets. Its Linux ARM64 release asset is a Linux
compiler and does not establish an Android runtime. HVM-64 is an experimental
Rust CPU implementation with 64-bit ports. HVM4 is a prelaunch C successor
whose default heap maps approximately 32 GiB of virtual address space. The
reviewed upstream alternatives did not document a ready-to-embed Android
Vulkan interaction-net evaluator.
[Bend 1](https://github.com/HigherOrderCO/Bend1) ·
[Bend 2 guide](https://github.com/bendlang/bend/blob/main/guide/GUIDE.md) ·
[Bend 2 release](https://github.com/bendlang/bend/releases/tag/v2.0.41) ·
[HVM-64](https://github.com/HigherOrderCO-archive/hvm-64) ·
[HVM4](https://github.com/HigherOrderCO/HVM4) ·
[HVM4 runtime memory](https://github.com/HigherOrderCO/HVM4/blob/main/src/hvm.c)

Lafont's peer-reviewed interaction-combinator work supplies the theoretical
foundation. For a fixed rewrite system, confluence describes the result of
different reduction orders. Replacing rules halfway through execution changes
the rewrite system. Confluence by itself cannot guarantee a consistent result,
state compatibility, or termination under that change. For a hot-reload
prototype, make each compiled graph version immutable. Start new evaluations
against the replacement after checking the state schema. Let old evaluations
finish on their original version or cancel them explicitly.
[Lafont, 1997](https://doi.org/10.1006/inco.1997.2643) ·
[Parallel interaction-net research](https://arxiv.org/abs/1404.0076) ·
[2025 Δ-Nets preprint](https://arxiv.org/abs/2505.20314)

Flat arenas can avoid a particular collector or dynamic-library lifetime
problem. Graph reduction still performs allocation, synchronization,
rewriting, and reclamation. A packed representation alone does not establish
lower peak memory, predictable UI latency, or a speedup over conventional Rust.
Measure the intended workload on phone silicon, and keep media and
deadline-sensitive UI work separate from planner experiments.

### What the HVM evidence supports

An upstream HVM2 `sum_tree` example computed 1,048,576 in 44,040,165
interactions using the Linux Rust debug evaluator. This single functional run
establishes a reproducible output in that configuration. It is outside the
compiled C or CUDA benchmark configurations and supplies no Android
throughput comparison. The HVM2 report labels itself a work in progress,
and FProPer 2024 lists it as a workshop talk. Its throughput figures are
author-reported. [HVM2 example](https://github.com/HigherOrderCO/HVM2/blob/654276018084b8f44a22b562dd68ab18583bfb5b/examples/sum_tree/main.hvm) ·
[FProPer program](https://icfp24.sigplan.org/details/fproper-2024-papers/6/HVM2-Iteraction-Combinator-Evaluator)

## Decision and device acceptance test

### Native prototyping with Makepad

Makepad's December 2026 source includes a native visual editing loop built
around Relax. Run a desktop example under `makepad run --ahead`, then use
`Shift+F10` to annotate a running window. Its request files include a
screenshot, comments, and widget paths where the picker can resolve them.
An attached coding agent edits source and writes status back. Relax applies
compatible Rust edits. Changes to type layouts or the Cargo dependency graph
can require a relaunch. Android patch latency and end-to-end edit time still
require device measurements. [Makepad live AI workflow](https://github.com/makepad/makepad/blob/15cf31c3a0f67f762acf7c382b8322554b6415d3/docs/agents/live-ai-workflow.md) ·
[Android build tooling](https://github.com/makepad/makepad/tree/15cf31c3a0f67f762acf7c382b8322554b6415d3/tools/cargo_makepad/src/android)

Use that native loop for a new custom GPU interface. Wasmtime and WIT add a
useful boundary when the app actually needs replaceable plug-ins. A swap
still needs compilation or AOT preparation, instantiation, a health check,
and an explicit state handoff. Keep state in the host or define a versioned
migration, bound plug-in time and memory, and switch instances after validation.
Wasmtime describes its Android support as less tested than its primary
desktop targets. [Wasmtime plug-in example](https://docs.wasmtime.dev/wasip2-plugins.html) ·
[Platform support](https://docs.wasmtime.dev/stability-platform-support.html)

For a recording app that already has WebView controls, serve the same HTML
and CSS in a desktop development preview and attach exact source locations
to clicked elements. Keep camera and codec surfaces with Android. Hardware
codecs handle video compression and decompression. GPU passes earn their
cost when they do actual scaling, color conversion, compositing, or effects.
Measure codec choice and sustained performance on the phone. A surface
input avoids application-side Java or Rust pixel copies, while the device's
driver and compositor determine the underlying buffer path.
[Android MediaCodec surface API](https://developer.android.com/reference/android/media/MediaCodec#createInputSurface()) ·
[Android codec capabilities](https://developer.android.com/reference/android/media/MediaCodecInfo#isHardwareAccelerated())

1. Keep the existing Android shell, capture stack, and Rust peer transport.
   Reload UI assets through an isolated development path first.
2. Install a small Dioxus/Subsecond ARM64 debug APK once. Record its installed
   APK hash, package update time, PID, and a state counter. Edit a pure Rust
   function and require a visible change, an intact counter, and the same APK
   hash, update time, and PID. A second experiment can instrument an equivalent
   function in the existing JNI host. Compare the integrations before changing
   the app's UI stack.
3. Move a visual effect to WGSL only where it has a clear use. Repeat the
   included compute probe on an ARM64 Android Vulkan device, then measure
   first pipeline creation, repeat compilation, and frame-time percentiles on
   a real render surface.
4. Treat Bend/HVM as a separate planner or graph experiment. Require an
   independently runnable Android build, a versioned graph replacement, and
   comparable device measurements before putting it on an interactive path.
