Soar-Lite (Rust) 0.1.0 for Linux (x86-64)
=========================================
#R Preview build for experimenting, not an official Soar release. The second half of this
#R file explains how Soar-Rust connects to other programs and how it differs from Soar 9.6.6.

Needs x86-64 Linux with glibc 2.34 or later (Ubuntu 22.04, Debian 12, RHEL 9 or newer).

Files
  soar-lite              Soar-Lite command line (like SoarCLI).
  soar-sml               Soar-Lite kernel that SML clients connect to over a socket, like a
                         Soar 9.6.6 kernel made with CreateKernelInNewThread(port). The Soar
                         Java Debugger connects to it with -remote.
  soar-lite-debugger.sh  Starts soar-sml and the Soar 9.6.6 Java Debugger connected to it.
  python/soarlite        Python module with the names of Soar's Python SML interface
                         (import soarlite.sml as sml); see python/README.md.
#R   library                Rule libraries for learning with uncertainty (a pilot):
#R                          source library/all.soar before your task.
#R   docs                   The Soar-Rust manual, and short guides to these rules, to the Soar
#R                          library and to the World Conventions (Markdown files).

Command line
      ./soar-lite                         interactive, like SoarCLI (exit to quit)
      ./soar-lite -s path/agent.soar      sources the file first, then interactive
      ./soar-lite --commands cmds.txt     runs the commands in the file, then exits

Run with the debugger
  1. Unpack SoarSuite_9.6.6 (needs Java, as for Soar's own debugger).
  2. Copy this SoarLite folder into the SoarSuite_9.6.6 folder, next to
     SoarJavaDebugger.sh.
  3. SoarLite/soar-lite-debugger.sh [path/agent.soar]
  The kernel's sourcing output appears in the terminal; the debugger's title bar shows the
  agent soar1. File > Load source file, the command box, Run/Step/Stop and the watch levels
  all go to Soar-Lite. Closing the debugger stops the kernel. PORT=N picks another port
  (default 12121, as Soar's own kernel).

  By hand:
      ./soar-sml --port 12121 --agent soar1 --source path/agent.soar
      java -Djava.library.path=bin -jar bin/SoarJavaDebugger.jar -remote -port 12121 -agent soar1
  (the second line from the SoarSuite_9.6.6 folder, after running Soar's setup.sh once)

Python
      PYTHONPATH=/path/to/SoarLite/python python3 -c "import soarlite.sml as sml; ..."
  (needs Python 3.8 or later). Code written for Soar's own module
  (import Python_sml_ClientInterface as sml), such as pysoarlib, runs unchanged with this
  folder on PYTHONPATH in place of Soar's lib folder.

Graphing Rete tokens in the debugger
  The debugger's "RHS bar chart" view can graph the live Rete token count after each
  decision cycle (the launch script adds the chart library in jfree/, which Soar 9.6.6
  does not ship). In the debugger: right-click a window > Replace window > "RHS Bar Chart
  View", then right-click the chart's bar > Properties and set "Name of RHS function" to
  tokens (and "Update automatically every n'th decision" to 1 for a live chart; otherwise it
  updates when a run stops). Then type
      stats --graph tokens
  and run. "stats --graph off" stops it. "stats --track" records each cycle's time,
  working-memory changes, firings and live tokens; "stats --cycle" (or --cycle-csv) prints
  them, as in Soar 9.6.6 with a tokens column added.

#L Scope: parser, working memory and preferences, all RHS functions, Rete matching, the
#L decision cycle, semantic memory, the full command set, the SML protocol for the debugger,
#L the embedding API with Python bindings. Not included: episodic memory, reinforcement
#L learning, working-memory activation, chunking, SVS (their commands are accepted and warn).
#R Scope: everything in the Lite build (parser, working memory and preferences, all RHS functions,
#R Rete matching, the decision cycle, semantic memory, the full command set, the SML protocol
#R for the debugger, the embedding API with Python bindings), plus reinforcement learning,
#R working-memory activation, episodic memory, chunking and SVS (with the `svs` inspection
#R commands, svs_query and the viewer connection).
#R `chunk merge-justifications` (on by default) drops repeated conditions from
#R justifications; turn it off to print justifications exactly as Soar 9.6.6 does.
