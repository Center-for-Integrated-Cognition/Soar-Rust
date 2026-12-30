"""Soar 9.6.6's Python SML client interface (Python_sml_ClientInterface) on Soar-Lite.

The classes and methods keep SML's names and calling conventions: Kernel, Agent, Identifier,
WMElement (StringElement, IntElement, FloatElement), the event ids, and the callback
signatures. The kernel is embedded: there is no connection, no remote client, and one thread.

The agent can run in another Python thread (pysoarlib's SoarClient.start): a run releases the
GIL, and other threads can make input changes, read output and stop the agent meanwhile; a
command from another thread waits for the run to end (a stop command stops it).

Input changes are buffered and made at the agent's next input phase, as SML does; elements made
on the client have timetag 0 until then. Output is read after each output phase; the commands
are the identifiers just added on the output link (cleared after each apply phase, as SML's
automatic change tracking does)."""

from . import _soarlite

# Event ids (values as in Soar 9.6.6's SML)
smlEVENT_AFTER_DECISION_CYCLE = 29
smlEVENT_PRINT = 47
smlEVENT_BEFORE_INPUT_PHASE = 13
smlEVENT_AFTER_ALL_OUTPUT_PHASES = 53
smlEVENT_AFTER_ALL_GENERATED_OUTPUT = 54
smlEVENT_SYSTEM_START = 3
smlEVENT_SYSTEM_STOP = 5
smlEVENT_BEFORE_RUN_STARTS = 33
smlEVENT_AFTER_RUN_ENDS = 34
smlEVENT_BEFORE_RUNNING = 35
smlEVENT_AFTER_RUNNING = 36
sml_PHASE = 0
sml_ELABORATION = 1
sml_DECIDE = 2
sml_UNTIL_OUTPUT = 3
sml_NONE = 0
sml_RUN_SELF = 1
sml_RUN_ALL = 2
smlEVENT_RHS_USER_FUNCTION = 48
smlEVENT_AFTER_AGENT_CREATED = 41
smlEVENT_BEFORE_AGENT_DESTROYED = 42
smlEVENT_BEFORE_AGENT_REINITIALIZED = 43
smlEVENT_AFTER_AGENT_REINITIALIZED = 44

smlRunFlags = 0

# Run states (sml_Events.h smlRunState)
sml_RUNSTATE_STOPPED = 0
sml_RUNSTATE_INTERRUPTED = 1
sml_RUNSTATE_RUNNING = 2
sml_RUNSTATE_HALTED = 3


class WMElement(object):
    """An element of working memory as the client holds it."""

    def __init__(self, agent, parent, attr, handle, kind, value):
        self._agent = agent
        self._parent = parent
        self._attr = attr
        self._h = handle
        self._kind = kind
        self._value = value
        self._out_tt = None

    def GetAttribute(self):
        return self._attr

    def GetIdentifier(self):
        return self._parent

    def GetIdentifierName(self):
        return self._parent.GetValueAsString()

    def GetValueType(self):
        # (SML's type names: a float element's is "double", sml_Names::kTypeDouble)
        return "double" if self._kind == "float" else self._kind

    def GetValueAsString(self):
        if self._kind == "float":
            # (ClientSML's to_string: an ostream with precision 16)
            return format(float(self._value), ".16g")
        return str(self._value)

    def GetTimeTag(self):
        if self._out_tt is not None:
            return self._out_tt
        return self._agent._a.timetag(self._h) if self._h else 0

    def IsIdentifier(self):
        return False

    def IsJustAdded(self):
        return getattr(self, "_just_added", False)

    def ConvertToIdentifier(self):
        return self if self.IsIdentifier() else None

    def ConvertToStringElement(self):
        return self if self._kind == "string" else None

    def ConvertToIntElement(self):
        return self if self._kind == "int" else None

    def ConvertToFloatElement(self):
        return self if self._kind == "float" else None

    def GetAgent(self):
        return self._agent

    def GetParent(self):
        return self._parent

    def DestroyWME(self):
        return self._agent.DestroyWME(self)

    def Refresh(self):
        return None


class StringElement(WMElement):
    def GetValue(self):
        return self._value

    def Update(self, value):
        self._agent.Update(self, value)


class IntElement(WMElement):
    def GetValue(self):
        return self._value

    def Update(self, value):
        self._agent.Update(self, value)


class FloatElement(WMElement):
    def GetValue(self):
        return self._value

    def Update(self, value):
        self._agent.Update(self, value)


class Identifier(WMElement):
    """An identifier: the input link, one the client made, or one on the output link."""

    def __init__(self, agent, parent, attr, handle, known, number, name=None):
        WMElement.__init__(self, agent, parent, attr, handle, "id", None)
        self._known = known
        self._n = number
        self._name = name
        self._children = []
        self._just_added = False

    def _ref(self):
        return (self._known, self._n)

    def IsIdentifier(self):
        return True

    def IsJustAdded(self):
        return self._just_added

    def GetValueAsString(self):
        if self._name is None:
            self._name = self._agent._a.id_name(self._known, self._n)
        return self._name or ""

    GetIdentifierSymbol = GetValueAsString

    def GetCommandName(self):
        return self._attr

    def GetNumberChildren(self):
        return len(self._children)

    def GetChild(self, i):
        return self._children[i] if 0 <= i < len(self._children) else None

    def FindByAttribute(self, attr, index):
        for c in self._children:
            if c.GetAttribute() == attr:
                if index == 0:
                    return c
                index -= 1
        return None

    def FindFromTimeTag(self, tt):
        for c in self._children:
            if c.GetTimeTag() == tt:
                return c
            if c.IsIdentifier() and c is not self:
                f = c.FindFromTimeTag(tt)
                if f is not None:
                    return f
        return None

    def AreChildrenModified(self):
        return False

    def DeleteAllChildren(self):
        for c in list(self._children):
            self._agent.DestroyWME(c)

    def CreateStringWME(self, attr, value):
        return self._agent.CreateStringWME(self, attr, value)

    def CreateIntWME(self, attr, value):
        return self._agent.CreateIntWME(self, attr, value)

    def CreateFloatWME(self, attr, value):
        return self._agent.CreateFloatWME(self, attr, value)

    def CreateIdWME(self, attr):
        return self._agent.CreateIdWME(self, attr)

    def CreateSharedIdWME(self, attr, shared):
        return self._agent.CreateSharedIdWME(self, attr, shared)

    def GetParameterValue(self, attr):
        c = self.FindByAttribute(attr, 0)
        return None if c is None else c.GetValueAsString()

    def AddStatusComplete(self):
        self._agent.CreateStringWME(self, "status", "complete")

    def AddStatusError(self):
        self._agent.CreateStringWME(self, "status", "error")

    def AddErrorCode(self, code):
        self._agent.CreateIntWME(self, "error-code", code)


class Agent(object):
    def __init__(self, kernel, name):
        self._kernel = kernel
        self._name = name
        self._a = _soarlite.Agent()
        if hasattr(self._a, "set_name"):
            self._a.set_name(name)
        self._print = []
        self._run_events = []
        self._input_link = Identifier(self, None, "input-link", 0, True, self._a.input_link())
        self._output_link = None
        self._out_ids = {}
        self._out_elems = {}
        self._last_result = ""
        self._last_ok = True
        self._output_handlers = []
        self._notify = []
        self._cb_counter = 0
        # (the run scheduler's per-agent state: AgentSML's run counters and flags)
        self._on_run_list = False
        self._init_run = 0
        self._last_run_result = 3
        self._completed_output = False
        self._generated_output = False
        self._init_out = 0
        self._a.set_update_handler(self._after_output)

    # -- events --

    def RegisterForPrintEvent(self, id, func, userData, ignoreOwnEchos=True, addToBack=True):
        self._print.append((func, userData))
        return len(self._print)

    def UnregisterForPrintEvent(self, cb_id):
        if 0 < cb_id <= len(self._print):
            self._print[cb_id - 1] = None
        return True

    def RegisterForRunEvent(self, id, func, userData, addToBack=True):
        self._run_events.append((id, func, userData))
        if id == smlEVENT_BEFORE_INPUT_PHASE:
            self._a.set_input_handler(self._before_input)
        return len(self._run_events)

    def UnregisterForRunEvent(self, cb_id):
        if 0 < cb_id <= len(self._run_events) and self._run_events[cb_id - 1] is not None:
            self._run_events[cb_id - 1] = None
            return True
        return False

    def _next_cb(self):
        self._cb_counter += 1
        return self._cb_counter

    def AddOutputHandler(self, attributeName, func, userData, addToBack=True):
        """func(userData, agent, attributeName, wme) for each element with this attribute
        added on the output link (after the output phase)."""
        for (i, a, f, u) in self._output_handlers:
            if a == attributeName and f == func and u is userData:
                return i
        i = self._next_cb()
        h = (i, attributeName, func, userData)
        if addToBack:
            self._output_handlers.append(h)
        else:
            self._output_handlers.insert(0, h)
        return i

    def RemoveOutputHandler(self, cb_id):
        n = len(self._output_handlers)
        self._output_handlers = [h for h in self._output_handlers if h[0] != cb_id]
        return len(self._output_handlers) != n

    def RegisterForOutputNotification(self, func, userData, addToBack=True):
        """func(userData, agent) after each output phase that changed the output link."""
        i = self._next_cb()
        self._notify.append((i, func, userData))
        return i

    def UnregisterForOutputNotification(self, cb_id):
        n = len(self._notify)
        self._notify = [h for h in self._notify if h[0] != cb_id]
        return len(self._notify) != n

    def SpawnDebugger(self, port=-1, jarpath=None):
        """The debugger connects to a kernel's SML port; this embedded kernel has none: run the
        agent in soar-sml (the SML server) and connect with CreateRemoteConnection instead."""
        return False

    def KillDebugger(self):
        return False

    def _before_input(self):
        self._flush_prints()
        for e in list(self._run_events):
            if e is not None and e[0] == smlEVENT_BEFORE_INPUT_PHASE:
                e[1](smlEVENT_BEFORE_INPUT_PHASE, e[2], self, 0)

    def SendSVSInput(self, text):
        self._a.svs_input(text)

    def SVSQuery(self, q):
        return self._a.svs_query(q)

    def GetSVSOutput(self):
        return ""

    def _flush_prints(self, extra=""):
        texts = self._a.take_prints()
        if extra:
            texts.append(extra)
        for t in texts:
            for p in self._print:
                if p is not None:
                    p[0](smlEVENT_PRINT, p[1], self, t)

    def _after_output(self):
        self._flush_prints()
        added = self._read_output()
        if added:
            for (i, f, u) in list(self._notify):
                f(u, self)
        if self._output_handlers:
            for w in added:
                for (i, a, f, u) in list(self._output_handlers):
                    if a == w.GetAttribute():
                        f(u, self, a, w)
        self._fire_run(smlEVENT_AFTER_DECISION_CYCLE)
        if self._kernel._multi:
            # (the scheduler fires the update-world events once every agent's output phase
            # is done: `TestForFiringUpdateWorldEvents`)
            self._completed_output = True
        else:
            self._kernel._fire_update(smlEVENT_AFTER_ALL_OUTPUT_PHASES)
            if added:
                self._kernel._fire_update(smlEVENT_AFTER_ALL_GENERATED_OUTPUT)

    def _fire_run(self, id):
        for e in list(self._run_events):
            if e is not None and e[0] == id:
                e[1](id, e[2], self, 0)

    # -- commands --

    def GetAgentName(self):
        return self._name

    def GetKernel(self):
        return self._kernel

    def ExecuteCommandLine(self, line, echoResults=False, noFilter=False):
        # (while the agent runs, a stop from one of its handlers or from another thread stops
        # it; other commands from another thread wait)
        if self._a.running() or self._kernel._multi:
            everyone = _stop_line(line)
            if everyone is not None:
                self._kernel._interrupt(None if everyone else self)
                self._last_result = ""
                self._last_ok = True
                return ""
        if _is_run_line(line):
            if len(self._kernel._agents) > 1:
                return self._kernel._run_line(self, line)
            k = self._kernel
            k._fire_system(smlEVENT_SYSTEM_START)
            self._fire_run(smlEVENT_BEFORE_RUN_STARTS)
            self._fire_run(smlEVENT_BEFORE_RUNNING)
            r = self._exec(line)
            self._fire_run(smlEVENT_AFTER_RUNNING)
            self._fire_run(smlEVENT_AFTER_RUN_ENDS)
            k._fire_system(smlEVENT_SYSTEM_STOP)
            return r
        return self._exec(line)

    def _exec(self, line):
        printed, result, err = self._a.execute_ok(line)
        self._flush_prints(printed)
        self._last_result = result
        self._last_ok = not err
        return result

    def GetLastCommandLineResult(self):
        return self._last_ok

    def IsProductionLoaded(self, name):
        r = self.ExecuteCommandLine("print %s" % name)
        return self._last_ok and bool(r.strip())

    def GetDecisionCycleCounter(self):
        r = self.ExecuteCommandLine("stats -d")
        try:
            return int(r.strip().split()[-1])
        except (ValueError, IndexError):
            return 0

    def RunSelfTilOutput(self):
        return self._kernel._direct_run(self, False, sml_UNTIL_OUTPUT, sml_PHASE, 1)

    def GetResultOfLastRun(self):
        return 0

    def SynchronizeInputLink(self):
        return True

    def SynchronizeOutputLink(self):
        return True

    def SetBlinkIfNoChange(self, state):
        return None

    def IsBlinkIfNoChange(self):
        return True

    def SetOutputLinkChangeTracking(self, setting):
        return None

    def IsAutoCommitEnabled(self):
        return True

    def LoadProductions(self, path, echoResults=True):
        r = self.ExecuteCommandLine("source {%s}" % path)
        return "Error" not in r

    def InitSoar(self):
        return self.ExecuteCommandLine("init-soar")

    def RunSelf(self, n, step=sml_DECIDE):
        return self._kernel._direct_run(self, False, step, step, n)

    def RunSelfForever(self):
        return self._kernel._direct_run(self, True, sml_DECIDE, sml_PHASE, 1)

    def GetRunState(self):
        if self._a.running_elsewhere():
            return sml_RUNSTATE_RUNNING
        return sml_RUNSTATE_HALTED if self._a.halted() else sml_RUNSTATE_STOPPED

    def StopSelf(self):
        self._a.stop()
        return True

    # -- input --

    def GetInputLink(self):
        return self._input_link

    GetILink = GetInputLink

    def _add(self, parent, attr, kind, value, cls):
        h = self._a.add(parent._known, parent._n, attr, kind, value)
        w = cls(self, parent, attr, h, kind, value)
        parent._children.append(w)
        return w

    def CreateStringWME(self, parent, attr, value):
        return self._add(parent, attr, "string", str(value), StringElement)

    def CreateIntWME(self, parent, attr, value):
        return self._add(parent, attr, "int", int(value), IntElement)

    def CreateFloatWME(self, parent, attr, value):
        return self._add(parent, attr, "float", float(value), FloatElement)

    def CreateIdWME(self, parent, attr):
        n = self._a.new_id()
        h = self._a.add(parent._known, parent._n, attr, "id", (False, n))
        w = Identifier(self, parent, attr, h, False, n, self._kernel._new_client_id(attr))
        parent._children.append(w)
        return w

    def CreateSharedIdWME(self, parent, attr, shared):
        h = self._a.add(parent._known, parent._n, attr, "id", shared._ref())
        w = Identifier(self, parent, attr, h, shared._known, shared._n)
        w._children = shared._children
        parent._children.append(w)
        return w

    def Update(self, wme, value):
        """A removal and an addition with a new timetag (blink-if-no-change)."""
        self._a.remove(wme._h)
        kind = wme._kind
        v = {"string": str, "int": int, "float": float}[kind](value)
        wme._h = self._a.add(wme._parent._known, wme._parent._n, wme._attr, kind, v)
        wme._value = v

    def DestroyWME(self, wme):
        self._a.remove(wme._h)
        p = wme._parent
        if p is not None and wme in p._children:
            p._children.remove(wme)
        return True

    def _refresh(self):
        """`WorkingMemory::Refresh` after init-soar: the input link's elements added again, in
        the order the client made them (an identifier's children once, at its first use)."""
        self._output_link = None
        self._out_elems = {}
        seen = set()

        def walk(ident):
            for w in list(ident._children):
                p = w._parent
                if isinstance(w, Identifier):
                    first = (w._known, w._n) not in seen
                    seen.add((w._known, w._n))
                    w._h = self._a.add(p._known, p._n, w._attr, "id", w._ref())
                    if first:
                        walk(w)
                else:
                    w._h = self._a.add(p._known, p._n, w._attr, w._kind, w._value)

        walk(self._input_link)

    def Commit(self):
        return True

    def IsCommitRequired(self):
        return False

    # -- output --

    def _read_output(self):
        rows = self._a.output()
        ids = {}
        old = self._out_elems
        elems = {}
        ol = self._a.output_link()
        if self._output_link is None and any(r[0] == ol for r in rows):
            self._output_link = Identifier(self, None, "output-link", 0, True, ol, None)
        if self._output_link is not None:
            self._output_link._children = []
            ids[ol] = self._output_link
        # a client's children come in the order it was sent them (Soar 9.6.6's SML client
        # appends each new element): the kernel gives each output phase's elements in
        # 9.6.6's order, and those seen before keep their places
        arr = getattr(self, "_out_arrival", {})
        nxt = getattr(self, "_out_next", 0)
        for r in rows:
            if r[6] not in arr:
                arr[r[6]] = nxt
                nxt += 1
        live = set(r[6] for r in rows)
        self._out_arrival = {t: n for t, n in arr.items() if t in live}
        self._out_next = nxt
        for (idn, idname, attr, kind, text, vid, tt) in sorted(rows, key=lambda r: self._out_arrival[r[6]]):
            if idn not in ids:
                ids[idn] = Identifier(self, None, "", 0, True, idn, idname)
                ids[idn]._name = idname
            parent = ids[idn]
            if kind == "id":
                if tt in old and isinstance(old[tt], Identifier):
                    w = old[tt]
                    w._children = []
                else:
                    w = Identifier(self, parent, attr, 0, True, vid, text)
                w._parent = parent
                ids.setdefault(vid, w)
            else:
                v = {"string": str, "int": int, "float": float}[kind](text)
                cls = {"string": StringElement, "int": IntElement, "float": FloatElement}[kind]
                w = cls(self, parent, attr, 0, kind, v)
            w._out_tt = tt
            elems[tt] = w
            parent._children.append(w)
        # the identifier elements' children are the identifiers' own
        for tt, w in elems.items():
            if isinstance(w, Identifier) and w._n in ids and ids[w._n] is not w:
                w._children = ids[w._n]._children
        fresh = set(self._a.just_added())
        for tt, w in elems.items():
            w._just_added = tt in fresh
        added = [elems[tt] for tt in sorted(elems) if tt not in old and elems[tt]._parent is self._output_link]
        self._out_elems = elems
        return added

    def GetOutputLink(self):
        return self._output_link

    def GetNumberCommands(self):
        return len(self._a.commands())

    def GetCommand(self, i):
        cmds = self._a.commands()
        if 0 <= i < len(cmds):
            return self._out_elems.get(cmds[i])
        return None

    def Commands(self):
        for t in self._a.commands():
            yield self._out_elems.get(t)

    def ClearOutputLinkChanges(self):
        self._a.clear_output_changes()
        for w in self._out_elems.values():
            w._just_added = False


_UNIT = {sml_PHASE: "p", sml_ELABORATION: "e", sml_DECIDE: "d", sml_UNTIL_OUTPUT: "o"}


def _is_run_line(line):
    t = line.split()[:1]
    return bool(t) and (t[0] in ("run", "r", "step", "s", "d") or t[0].startswith("run"))


def _stop_line(line):
    """Whether a `soar stop` line stops every agent (True) or, with --self, its own only
    (False); None for any other line."""
    t = line.split()
    if t[:1] in (["stop"], ["ss"], ["stop-soar"]):
        t[:1] = ["soar", "stop"]
    if t[:2] != ["soar", "stop"]:
        return None
    return {(): True, ("-s",): False, ("--self",): False}.get(tuple(t[2:]))


class Kernel(object):
    """The embedded kernel: agents run in the caller's thread."""

    def __init__(self):
        self._agents = []
        self._update = []
        self._system = []
        self._multi = False
        self._run_flags = sml_NONE
        self._agent_events = []
        self._rhs = {}
        self._cb_counter = 0
        self._error = ""
        # (ClientSML's m_IdCounter: the first name a client makes is numbered 2)
        self._id_counter = 1

    def _new_client_id(self, attr):
        """`WorkingMemory::GenerateNewID`: the attribute's first letter in lower case ('a' if
        it is not a letter) and the kernel's next number."""
        self._id_counter += 1
        c = attr[:1].lower()
        if not ("a" <= c <= "z"):
            c = "a"
        return c + str(self._id_counter)

    @staticmethod
    def CreateKernelInCurrentThread(optimized=True, port=0):
        return Kernel()

    @staticmethod
    def CreateKernelInNewThread(port=0):
        return Kernel()

    def HadError(self):
        return bool(self._error)

    def GetLastErrorDescription(self):
        return self._error

    @staticmethod
    def CreateRemoteConnection(sharedFileSystem=True, pIPaddress=None, port=12121, ignoreOutput=False):
        """This module embeds the kernel and has no SML client: connect to soar-sml (the SML
        server) with Soar's own Python_sml_ClientInterface instead."""
        k = Kernel()
        k._error = "Soar-Rust's Python module has no remote connection (use Soar's SML client with soar-sml)"
        return k

    def SetAutoCommit(self, commit):
        return None

    def IsAutoCommitEnabled(self):
        return True

    def CreateAgent(self, name):
        a = Agent(self, name)
        self._agents.append(a)
        a._a.set_reinit_handler(lambda before, a=a: self._reinit(a, before))
        a._a.set_rhs_handler(lambda name, arg, a=a: self._call_rhs(a, name, arg))
        self._fire_agent(smlEVENT_AFTER_AGENT_CREATED, a)
        return a

    def AddRhsFunction(self, name, func, userData, addToBack=True):
        """A function the agent calls with (exec name args...): func(smlEVENT_RHS_USER_FUNCTION,
        userData, agent, name, argument) returns the result string."""
        self._cb_counter += 1
        self._rhs[name] = (self._cb_counter, func, userData)
        return self._cb_counter

    def RemoveRhsFunction(self, cb_id):
        for n, (i, f, u) in list(self._rhs.items()):
            if i == cb_id:
                del self._rhs[n]
                return True
        return False

    def _call_rhs(self, agent, name, arg):
        h = self._rhs.get(name)
        if h is None:
            return None
        agent._flush_prints()
        r = h[1](smlEVENT_RHS_USER_FUNCTION, h[2], agent, name, arg)
        return r if isinstance(r, str) else ""

    def RegisterForAgentEvent(self, id, func, userData, addToBack=True):
        """func(id, userData, agent)."""
        self._cb_counter += 1
        self._agent_events.append((self._cb_counter, id, func, userData))
        return self._cb_counter

    def UnregisterForAgentEvent(self, cb_id):
        n = len(self._agent_events)
        self._agent_events = [e for e in self._agent_events if e[0] != cb_id]
        return len(self._agent_events) != n

    def _reinit(self, agent, before):
        if before:
            agent._flush_prints()
            self._fire_agent(smlEVENT_BEFORE_AGENT_REINITIALIZED, agent)
        else:
            # (the kernel's own handler comes first: `Agent::Refresh`)
            agent._refresh()
            self._fire_agent(smlEVENT_AFTER_AGENT_REINITIALIZED, agent)

    def _fire_agent(self, id, agent):
        for (_, eid, f, u) in list(self._agent_events):
            if eid == id:
                f(id, u, agent)

    def DestroyAgent(self, agent):
        self._fire_agent(smlEVENT_BEFORE_AGENT_DESTROYED, agent)
        if agent in self._agents:
            self._agents.remove(agent)
        # (the Rust agent holds the update handler, a bound method of the Python agent: a
        # cycle Python's collector cannot see; drop it so the agent's memory is freed)
        if agent._a is not None:
            agent._a.set_update_handler(None)
            agent._a.set_input_handler(None)
            agent._a.set_reinit_handler(None)
            agent._a.set_rhs_handler(None)
            agent._a = None
        return True

    def GetNumberAgents(self):
        return len(self._agents)

    def GetAgent(self, name):
        for a in self._agents:
            if a._name == name:
                return a
        return None

    def GetAgentByIndex(self, i):
        return self._agents[i] if 0 <= i < len(self._agents) else None

    def RegisterForUpdateEvent(self, id, func, userData, addToBack=True):
        self._update.append((func, userData, id))
        return len(self._update)

    def RegisterForSystemEvent(self, id, func, userData, addToBack=True):
        """func(id, userData, kernel): system start and stop."""
        self._cb_counter += 1
        self._system.append((self._cb_counter, id, func, userData))
        return self._cb_counter

    def UnregisterForSystemEvent(self, cb_id):
        n = len(self._system)
        self._system = [e for e in self._system if e[0] != cb_id]
        return len(self._system) != n

    def _fire_system(self, id):
        for (_, eid, f, u) in list(self._system):
            if eid == id:
                f(id, u, self)

    def UnregisterForUpdateEvent(self, cb_id):
        if 0 < cb_id <= len(self._update):
            self._update[cb_id - 1] = None
        return True

    def _fire_update(self, id):
        for u in list(self._update):
            if u is not None and u[2] == id:
                u[0](id, u[1], self, self._run_flags)

    def ExecuteCommandLine(self, line, agentName=None, echoResults=False, noFilter=False):
        a = self.GetAgent(agentName) if agentName else (self._agents[0] if self._agents else None)
        return a.ExecuteCommandLine(line) if a else ""

    def RunAllAgents(self, n, step=sml_DECIDE, interleave=sml_PHASE):
        return self._direct_run(None, False, step, interleave, n)

    def RunAllAgentsForever(self, interleave=sml_PHASE):
        return self._direct_run(None, True, sml_DECIDE, interleave, 1)

    def RunAllTilOutput(self, interleave=sml_PHASE):
        return self._direct_run(None, False, sml_UNTIL_OUTPUT, interleave, 1)

    # -- running several agents: a port of `RunScheduler::RunScheduledAgents` (as soar-sml's
    # run_sched); a kernel of one agent runs it through its run command --

    def _direct_run(self, agent, forever, step, interleave, count):
        """`KernelSML::DirectRun` (the in-process Run* methods)."""
        if not self._agents:
            return "There are no agents to run"
        unit = _UNIT.get(step, "d")
        if len(self._agents) == 1:
            a = self._agents[0]
            line = "run --self" if agent is not None else "run"
            if not forever:
                line += " -%s %d" % (unit, count)
            a.ExecuteCommandLine(line)
        else:
            self._run_sched(agent or self._agents[0], agent is not None, None if forever else count, "d" if forever else unit, _UNIT.get(interleave, "p"))
        return "DirectRun completed"

    def _run_line(self, agent, line):
        """A run command in a kernel of several agents."""
        err, count, unit, me, inter = agent._a.run_opts(line)
        if err is not None:
            return agent._exec(line)
        forever = count is None
        # (`DefaultInterleaveStepSize`; a run command checks a given one)
        if inter is None:
            inter = "p" if forever else unit
        r = self._run_sched(agent, me, count, unit, inter)
        agent._last_result = r
        agent._last_ok = True
        return r

    def _run_sched(self, agent, me, count, unit, inter):
        forever = count is None
        count = 1 if forever else max(count, 0)
        ags = sorted(self._agents, key=lambda a: a._name)
        n = len(ags)
        st = [a._a.sched_state() for a in ags]
        halted0 = [s[3] for s in st]
        for i, a in enumerate(ags):
            if not halted0[i]:
                a._on_run_list = (not me) or a is agent
        sched = [not halted0[i] and ags[i]._on_run_list for i in range(n)]
        was_on = [a._on_run_list for a in ags]
        init_run = [a._init_run for a in ags]
        result = [a._last_run_result for a in ags]
        self._run_flags = sml_RUN_SELF if me else sml_RUN_ALL
        # (0 stopped, 2 halted, 3 interrupted)
        state = [2 if h else 0 for h in halted0]
        agent._a.sched_mark()
        for i in range(n):
            if sched[i]:
                init_run[i] = ags[i]._a.sched_counter(unit)
        local = [0] * n
        flag_dc = [False] * n
        self._run_agents, self._run_stops = ags, flag_dc
        self._multi = True
        try:
            self._fire_system(smlEVENT_SYSTEM_START)
            self._test_update_world(ags, sched, was_on, state)
            for a in ags:
                a._completed_output = False
                a._generated_output = False
                a._init_out = a._a.sched_state()[2]
            for i, a in enumerate(ags):
                if sched[i]:
                    a._a.sched_begin()
                    a._fire_run(smlEVENT_BEFORE_RUN_STARTS)
                    a._fire_run(smlEVENT_BEFORE_RUNNING)
                    result[i] = 3
            stop_at = [a._a.sched_state()[1] for a in ags]
            pos = lambda i: ags[i]._a.sched_state()[0]
            counter = lambda i: ags[i]._a.sched_counter(unit)
            # (bug #710: a run by decisions that starts away from the stop phase runs one fewer)
            if unit == "d" and not forever and count > 0:
                if not all(pos(i) == stop_at[i] for i in range(n) if sched[i]):
                    count -= 1

            def finished(i):
                f = (not forever) and counter(i) - init_run[i] >= count
                if (unit == "d" or forever) and flag_dc[i]:
                    f = True
                return f

            def step(i, u):
                if state[i] != 0:
                    return 0
                a = ags[i]
                r, stop, everyone = a._a.sched_step(u, flag_dc[i])
                if a._completed_output:
                    a._generated_output |= a._a.sched_state()[2] != a._init_out
                if stop:
                    for j in range(n):
                        if everyone or j == i:
                            flag_dc[j] = True
                if r == 0:      # halted
                    state[i] = 2
                    return 3
                if r == 1:      # goal stack too deep: every agent interrupted
                    for j in range(n):
                        if state[j] == 0:
                            state[j] = 3
                    state[i] = 3
                    return 2
                if r == 2:
                    return 3
                state[i] = 3
                return 4 if r == 3 else 2

            def run_ends(i):
                a = ags[i]
                a._flush_prints(a._a.sched_run_ends())
                a._fire_run(smlEVENT_AFTER_RUNNING)
                a._fire_run(smlEVENT_AFTER_RUN_ENDS)

            run_finished = count == 0 or all(finished(i) for i in range(n))
            while not run_finished:
                run_finished = True
                on_step = list(sched)
                while any(sched[i] and on_step[i] for i in range(n)):
                    for i in range(n):
                        if not on_step[i]:
                            continue
                        res = step(i, inter)
                        # (`CompletedRunType`)
                        if counter(i) > init_run[i] + local[i]:
                            local[i] += 1
                            on_step[i] = False
                        else:
                            run_finished = False
                        if state[i] != 0 or finished(i):
                            sched[i] = False
                            result[i] = res
                            if unit != "d" and not forever:
                                run_ends(i)
                        else:
                            run_finished = False
                self._test_update_world(ags, sched, was_on, state)
                if all(finished(i) for i in range(n)):
                    run_finished = True
            # `MoveTo_StopBeforePhase`
            if unit == "d" or forever:
                for i in range(n):
                    if not was_on[i]:
                        continue
                    r = result[i]
                    if pos(i) == stop_at[i] and state[i] == 0 and flag_dc[i]:
                        state[i] = 3
                        r = step(i, "p")
                    while pos(i) != stop_at[i] and r == 3:
                        r = step(i, "p")
                        if pos(i) == 0:
                            break
                    result[i] = r
                self._test_update_world(ags, sched, was_on, state)
                for i in range(n):
                    if not was_on[i]:
                        continue
                    r = result[i]
                    while pos(i) != stop_at[i] and r == 3:
                        r = step(i, "p")
                    result[i] = r
                    run_ends(i)
            self._fire_system(smlEVENT_SYSTEM_STOP)
        finally:
            for a in ags:
                a._a.sched_finish()
            self._multi = False
        for i, a in enumerate(ags):
            a._init_run = init_run[i]
            a._last_run_result = result[i]
        # (`GetOverallRunResult`, `AnAgentHaltedDuringRun`)
        interrupted = any(r == 2 for r in result)
        halted = any(was_on[i] and state[i] == 2 for i in range(n))
        out, r = agent._a.sched_result(interrupted, halted)
        agent._flush_prints(out)
        return r

    def _test_update_world(self, ags, sched, was_on, state):
        """`TestForFiringUpdateWorldEvents`."""
        running = [a for i, a in enumerate(ags) if sched[i]]
        if running:
            fire = all(a._completed_output for a in running)
        else:
            fire = any(was_on[i] and state[i] != 2 and a._completed_output for i, a in enumerate(ags))
        if not fire:
            return
        gen = all(a._generated_output for a in running)
        self._fire_update(smlEVENT_AFTER_ALL_OUTPUT_PHASES)
        for a in ags:
            a._completed_output = False
        if gen:
            self._fire_update(smlEVENT_AFTER_ALL_GENERATED_OUTPUT)
            for a in ags:
                a._generated_output = False
                a._init_out = a._a.sched_state()[2]

    def _interrupt(self, agent):
        """`Interrupt(sml_STOP_AFTER_DECISION_CYCLE)` during a run, for one agent or for all
        (None)."""
        if self._multi:
            for i, a in enumerate(self._run_agents):
                if agent is None or a is agent:
                    self._run_stops[i] = True
        else:
            for a in self._agents if agent is None else [agent]:
                if a._a.running():
                    a._a.stop()

    def StopAllAgents(self):
        for a in self._agents:
            a.StopSelf()
        return True

    def Shutdown(self):
        for a in list(self._agents):
            self.DestroyAgent(a)

    def CheckForIncomingCommands(self):
        return False
