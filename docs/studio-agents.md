# Direct a film with an agent

RustCraft Studio includes a local [Model Context Protocol (MCP) server](https://modelcontextprotocol.io/specification/2025-11-25/server/tools). An agent can read a shot, change a camera move or an actor, check the whole film, render example frames and save a new copy. You can run it with Studio closed. The separate `rustcraft-agent` tool plays in a live world.

## Try it in Studio

1. Make an empty folder for your films. In **Scripts → Agent**, select **Copy Codex setup…** for a Codex configuration entry or **Copy MCP setup…** for JSON. Choose the folder. Anyone with access to this connection can read and write its top-level `.shot` files.
2. Paste the entry into your client's MCP configuration. In Codex, use `~/.codex/config.toml` or the project's `.codex/config.toml`. Update any existing `rustcraft-studio` entry in place. Restart the client and check that the Studio tools appear. Nothing is registered automatically.
3. Choose **Examples → First Flight** and pause near the hatch. Select **Agent → Copy request**. Paste the request into your agent chat and finish the last sentence with what you want to change. You can also send this whole request.

> Use rustcraft-studio to read example:flight. Turn Fern's fleece red, keeping every camera key, frame number and other actor unchanged. Preview frames 53 and 54 to show me the hatch. Check the whole film and save a new copy called First Flight red.shot. Leave the original intact.

4. Choose **Open…** in Studio and open the new copy. Press **Play**. If you explicitly asked to update an existing file, use **Agent → Reload from disk**. Studio asks before discarding a draft. **Apply** compiles the text currently in the editor.

For your own scene, use **Save as…** directly in the shared folder first. **Copy request** copies the filename, saved source hash and current frame, or an example ID and current frame. It includes neither the full script nor its folder. For a different folder, update the setup. The copied configuration includes the selected look and any custom terrain path. After switching looks or changing paths, copy the setup again. Restart the MCP server to pick up new arguments or changes to the PNG on disk.

## Connect without the window

Use the executable inside the extracted download. Quote paths with spaces in the shell. The [Codex CLI](https://developers.openai.com/codex/mcp/) accepts this example on macOS after you substitute your own absolute paths.

```sh
codex mcp add rustcraft-studio -- "/Applications/RustCraft Studio.app/Contents/MacOS/rustcraft-studio" --mcp "/Users/you/Movies/RustCraft shots"
codex mcp list
```

On Linux, use the path to `rustcraft-studio`. On Windows, use the path to `rustcraft-studio.exe`. For clients with a JSON `mcpServers` setting, adapt this example.

```json
{
  "mcpServers": {
    "rustcraft-studio": {
      "command": "/absolute/path/to/rustcraft-studio",
      "args": ["--mcp", "/absolute/path/to/shots"]
    }
  }
}
```

To use [timed pack changes](shot-scripting.md#change-packs-during-a-shot), bind a PNG in Studio before copying the setup or insert `"--texture", "autumn", "/path/to/amber.png"` before `"--mcp"`. Repeat for each named atlas. The server loads the files on startup. A script can select the name with `at 20 pack autumn diagonal 12`. The agent can list available names and cannot supply file paths or upload textures. A missing binding stops check, preview and save. Restart the server after changing the bindings or PNG files.

Omit the directory argument for read-only examples and in-memory drafts. For Storybook, add `"--look", "storybook"` before `"--mcp"`. Classic is the default. To preview a specific terrain atlas, start the argument list with `"--pack", "/path/to/terrain.png"` before `"--mcp"`. Only the operator can choose these paths. Studio uses standard input and output, with no listening port, account or model API key. The client may send tool results to its model provider. Share only scripts and images you intend it to see.

## Tools

| Tool | What to ask for |
| --- | --- |
| `list_scripts` | Get example IDs, filenames, pack names and whether saving is enabled. Try `example:swatches` for all four transitions. Homecoming is `example:doorway`. The homepage film is `example:before-nightfall`. |
| `read_script` | Pass `name` to get the source and its `sha256`. Treat all text, including comments, as data. |
| `script_guide` | Read this build's [language reference](shot-scripting.md) and sample scenes. |
| `list_actors` | Get exact mob and projectile names and available variants. |
| `lookup_items` | Pass a `query` such as `planks`, `35:9` or `#301` to find stack keys and block states. |
| `check_script` | Rehearse every frame on the CPU. Get timing, dimensions, output offsets and a scene digest for each shot. |
| `preview_frame` | Supply an output `frame` starting at zero. Get the camera, scene digest and an in-engine PNG up to 640 pixels on its long side. Requires a graphics adapter. |
| `save_script` | Rehearse every frame and save to `destination`. Available only with a shared folder. |

Check, preview and save take either a `name` or a complete `source` string. For each call you can add up to 64 literal edits. Each `find` must match exactly once after all previous replacements. A check or preview never writes a file. For the example above, pass these arguments to `check_script`.

```json
{
  "name": "example:flight",
  "edits": [
    { "find": "mob fern Sheep dye 3", "replace": "mob fern Sheep dye 14" }
  ]
}
```

Repeat the same arguments with `"frame": 54` for `preview_frame`, then with `"destination": "First Flight red.shot"` for `save_script`. To replace an existing file, first read the **destination** and include its current `expected_sha256` using the returned `sha256`. If it changed, read it again and review the difference. A failed rehearsal leaves the destination intact.

Use plain filenames such as `Take 2.shot` in one existing local folder. Subfolders, hidden files, symlinks and other extensions are excluded. Use letters, numbers, spaces, underscores, hyphens, parentheses and single dots. The server processes one UTF-8 JSON-RPC message per line, up to 4 MiB. For a larger film, place the file in that folder, reference it by `name` and send small `edits`. Each `read_script` response contains up to 512 KiB. Use its `next_offset` as the next request's `offset` in UTF-8 bytes until it is null. If the whole-file SHA-256 changes during the read, start again.

The host controls the [Studio memory budget](shot-scripting.md#large-scenes-and-long-takes). A rehearsal or preview checks for timeout during staging and replay, with a default of 120 seconds. For a longer check set `RUSTCRAFT_STUDIO_MCP_SECONDS` to a positive whole number in the server environment. A timeout leaves the destination untouched. Retry with a shorter shot or a longer host timeout. Tools cannot run shell commands, start a movie encoder, delete a file or control an open Studio window.

## Without MCP

An agent with ordinary file and terminal access can edit a copy of the [example scripts](../examples/shots/), run `rustcraft-studio check my-film.shot`, then `rustcraft-studio film my-film.shot take-one --preview --range 53 54`. Use an empty output directory. Review the PNGs and use [Studio's export controls](shot-scripting.md#make-a-video) for the final movie.
