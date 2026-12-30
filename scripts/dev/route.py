"""What PipeWire knows of the given processes' streams: their state, what they asked for, and
the names of the nodes they are linked to: the run's own test device by its name, anything
else as ANOTHER DEVICE. Reads `pw-dump` on standard input.

    pw-dump | python3 -I route.py DEVICE PID..."""
import json, sys
device, pids = sys.argv[1], set(sys.argv[2:])
objects = json.load(sys.stdin)
nodes = {o["id"]: o for o in objects if o.get("type") == "PipeWire:Interface:Node"}
clients = {o["id"] for o in objects if o.get("type") == "PipeWire:Interface:Client"
           and str(o.get("info", {}).get("props", {}).get("application.process.id")) in pids}
def of_process(node):
    props = node.get("info", {}).get("props", {})
    return str(props.get("application.process.id")) in pids or props.get("client.id") in clients
mine = [n for n in nodes.values() if of_process(n)]
for node in mine:
    props = node["info"]["props"]
    linked = set()
    for o in objects:
        if o.get("type") == "PipeWire:Interface:Link":
            info = o.get("info", {})
            if info.get("output-node-id") == node["id"]:
                other = nodes.get(info.get("input-node-id"), {}).get("info", {}).get("props", {}).get("node.name", "?")
                linked.add(other if other == device else "ANOTHER DEVICE")
    print("state=%s media.class=%s target=%s linked_to=%s" % (
        node["info"].get("state"), props.get("media.class"),
        props.get("target.object", props.get("node.target")), sorted(linked) or "nothing"))
if not mine:
    print("no node of these processes")
