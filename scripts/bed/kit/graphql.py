"""Just enough GraphQL for a stand-in: parses a query or a mutation with variables, aliases and
arguments, and answers it from plain dicts. A field's value is the dict's entry; a callable
entry is called with the field's arguments, so `score(format: POINT_100)` can answer per format.
Fragments, directives and introspection are not needed by anything Anibeam sends."""

import json
import re

TOKEN = re.compile(
    r'\s+|,|#[^\n]*|(?P<str>"(?:[^"\\]|\\.)*")|(?P<num>-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?)'
    r"|(?P<name>[_A-Za-z][_0-9A-Za-z]*)|(?P<punct>\.\.\.|[{}()\[\]:$!=@])"
)


class Error(Exception):
    pass


def tokens(text):
    out, at = [], 0
    while at < len(text):
        m = TOKEN.match(text, at)
        if not m:
            raise Error(f"Syntax Error: unexpected {text[at:at + 20]!r}")
        at = m.end()
        for kind in ("str", "num", "name", "punct"):
            if m.group(kind) is not None:
                out.append((kind, m.group(kind)))
    return out


class Parser:
    def __init__(self, text):
        self.t, self.i = tokens(text), 0

    def peek(self, value=None):
        if self.i >= len(self.t):
            return None
        kind, v = self.t[self.i]
        return v if value is None or v == value else None

    def take(self, value=None):
        if self.i >= len(self.t):
            raise Error("Syntax Error: unexpected end")
        kind, v = self.t[self.i]
        if value is not None and v != value:
            raise Error(f"Syntax Error: expected {value} and got {v}")
        self.i += 1
        return kind, v

    def document(self):
        kind = "query"
        if self.peek() in ("query", "mutation"):
            kind = self.take()[1]
            if self.peek() not in ("(", "{"):
                self.take()
            if self.peek("("):
                self.take("(")
                while not self.peek(")"):
                    self.take("$")
                    self.take()
                    self.take(":")
                    self.type_ref()
                    if self.peek("="):
                        self.take("=")
                        self.value()
                self.take(")")
        return kind, self.selections()

    def type_ref(self):
        if self.peek("["):
            self.take("[")
            self.type_ref()
            self.take("]")
        else:
            self.take()
        if self.peek("!"):
            self.take("!")

    def selections(self):
        self.take("{")
        out = []
        while not self.peek("}"):
            name = self.take()[1]
            alias = name
            if self.peek(":"):
                self.take(":")
                name = self.take()[1]
            args = {}
            if self.peek("("):
                self.take("(")
                while not self.peek(")"):
                    key = self.take()[1]
                    self.take(":")
                    args[key] = self.value()
                self.take(")")
            sub = self.selections() if self.peek("{") else None
            out.append((alias, name, args, sub))
        self.take("}")
        return out

    def value(self):
        kind, v = self.take()
        if v == "$":
            return ("var", self.take()[1])
        if kind == "str":
            return json.loads(v)
        if kind == "num":
            return float(v) if any(c in v for c in ".eE") else int(v)
        if v == "[":
            items = []
            while not self.peek("]"):
                items.append(self.value())
            self.take("]")
            return items
        if v == "{":
            obj = {}
            while not self.peek("}"):
                key = self.take()[1]
                self.take(":")
                obj[key] = self.value()
            self.take("}")
            return obj
        return {"true": True, "false": False, "null": None}.get(v, v)


def bind(value, variables):
    """Arguments with their variables put in. A variable the request left out is absent, as
    GraphQL has it, which is not the same as null."""
    if isinstance(value, tuple) and value[:1] == ("var",):
        return variables.get(value[1], _ABSENT)
    if isinstance(value, list):
        return [bind(v, variables) for v in value]
    if isinstance(value, dict):
        return {k: bind(v, variables) for k, v in value.items()}
    return value


_ABSENT = object()


def parse(query):
    return Parser(query).document()


def project(value, sub, variables):
    """`value` cut down to the selection `sub`."""
    if sub is None or value is None:
        return value
    if isinstance(value, list):
        return [project(v, sub, variables) for v in value]
    out = {}
    for alias, name, args, inner in sub:
        args = {k: v for k, v in ((k, bind(v, variables)) for k, v in args.items()) if v is not _ABSENT}
        field = value.get(name) if isinstance(value, dict) else None
        if callable(field):
            field = field(args)
        out[alias] = project(field, inner, variables)
    return out


def execute(query, variables, roots):
    """Answers a request. `roots` maps a root field to a function of (args) giving its value, for
    queries and mutations alike. Returns (data, errors): a root that raises Error answers null
    and its message, as AniList does."""
    kind, fields = parse(query)
    data, errors = {}, []
    for alias, name, args, sub in fields:
        args = {k: v for k, v in ((k, bind(v, variables or {})) for k, v in args.items()) if v is not _ABSENT}
        resolve = roots.get(name)
        if resolve is None:
            errors.append({"message": f'Cannot query field "{name}" on type "{kind.title()}".', "status": 400})
            data[alias] = None
            continue
        try:
            data[alias] = project(resolve(args), sub, variables or {})
        except Error as e:
            status = e.args[1] if len(e.args) > 1 else 400
            errors.append({"message": e.args[0], "status": status})
            data[alias] = None
    return kind, [f[1] for f in fields], data, errors
