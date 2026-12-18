"""The jobs test_worker.py starts with start_worker: what each holds lives from call to call, in its worker process."""

import asyncio
import sys


def start(input, tools):
    input = input or {}
    if input.get("throw"):
        raise ValueError("the start's own")
    if input.get("none"):
        return {"count": 3, "_hidden": lambda args, tools: 0}
    state = {"total": 0, "order": [], "kept": []}

    def add(n, tools):
        state["total"] += n
        return state["total"]

    def total(_, tools):
        return state["total"]

    async def slow(args, tools):
        state["order"].append(f"{args['tag']}+")
        await asyncio.sleep(args["s"])
        state["order"].append(f"{args['tag']}-")
        return args["tag"]

    def order(_, tools):
        return state["order"]

    def throws(_, tools):
        raise TypeError("the call's own")

    def unsendable(_, tools):
        return lambda: 1

    def echo(args, tools):
        return args

    def grow(mib, tools):
        state["kept"].append(bytes(range(256)) * (mib << 12))  # written, so resident
        return len(state["kept"])

    def core(_, tools):
        return None if tools.fastwsp is None else tools.fastwsp.__version__

    def loaded(_, tools):
        return "fastwsp" in sys.modules

    def digest(_, tools):
        from fastwsp.ground.block import Block

        block = tools.core(lambda: Block.from_i32([3], [1, 2, 3]))
        return tools.core(block.digest)

    def send(messages, tools):
        for message in messages:
            tools.send(message)
        return len(messages)

    def spin(_, tools):
        tools.sample()
        while True:
            tools.core(lambda: 0)

    def exit(code, tools):
        sys.exit(code)

    def prints(_, tools):
        print("a print of the job's own, which goes to stderr")
        return "still framed"

    return {name: fn for name, fn in locals().items() if callable(fn) and name not in ("input", "tools", "state")}


async def start_later(input, tools):
    await asyncio.sleep(0.01)
    return {"ping": lambda args, tools: "pong"}


class Counter:
    """A class is a job too: its instance's methods are what it answers to."""

    def __init__(self, input, tools):
        self.n = input

    def add(self, k, tools):
        self.n += k
        return self.n

    @property
    def double(self):
        return 2 * self.n

    def _hidden(self, args, tools):
        return 0

    @staticmethod
    def twice(k, tools):
        return 2 * k


def nothing(input, tools):
    return 42
