import Foundation
import LynxAgent
import LynxKit

let help = """
maclynx-mcp: MacLynx for AI agents (MCP) and editors (DAP), over standard input and output.

  maclynx-mcp --attach        Drive the console in the MacLynx window (the app must be open)
  maclynx-mcp                 Drive a console of its own, without a window
  maclynx-mcp --dap           Be a debug adapter, for VS Code and other editors
  maclynx-mcp --dap --attach  …debugging in the MacLynx window

  --boot FILE                Your own copy of the Lynx’s boot ROM, for cartridges with an encrypted start
                             (without --attach: the app has its own setting)
"""

var arguments = Array(CommandLine.arguments.dropFirst())
func fail(_ s: String) -> Never { FileHandle.standardError.write(Data((s + "\n").utf8)); exit(1) }

var setup = Setup()
if let i = arguments.firstIndex(of: "--boot") {
    guard i + 1 < arguments.count else { fail("--boot needs a file.") }
    setup.boot = arguments[i + 1]
    do {
        guard let r = try Lynx.command("system", ["path": arguments[i + 1]]) as? JSON, r["valid"] as? Bool == true else { fail("“\(arguments[i + 1])” isn’t a Lynx boot ROM.") }
    } catch { fail(error.localizedDescription) }
    arguments.removeSubrange(i...i + 1)
}

if arguments.contains("--help") || arguments.contains("-h") {
    print(help)
} else if let odd = arguments.first(where: { !["--attach", "--dap"].contains($0) }) {
    fail("There’s no “\(odd)” option.\n\n\(help)")
} else if arguments.contains("--attach"), arguments.contains("--dap") {
    do { try DAPRelay.run() } catch { fail(error.localizedDescription) }
} else if arguments.contains("--attach") {
    MCPServer(tools: AppConnection(), instructions: agentInstructions).run()
} else if arguments.contains("--dap") {
    DAPServer(machine: HeadlessMachine(setup: setup)).run()
} else {
    MCPServer(tools: LynxTools(machine: HeadlessMachine(setup: setup)), instructions: agentInstructions).run()
}
