import { spawnSync } from 'node:child_process'
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { inspectGlb, requiredModels } from './check-landscape-assets.mjs'

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const target = resolve(root, 'rust/target')
const manifest = resolve(root, 'rust/ecosim-bevy/Cargo.toml')
const domainManifest = resolve(root, 'rust/ecosim-restoration/Cargo.toml')
const mode = process.argv[2]

function run(command, args, capture = false, buildTarget = target) {
  const result = spawnSync(command, args, {
    cwd: root,
    stdio: capture ? 'pipe' : 'inherit',
    encoding: 'utf8',
    env: { ...process.env, CARGO_TARGET_DIR: buildTarget },
  })
  if (result.error) throw new Error(`Could not run ${command}: ${result.error.message}`)
  if (result.status !== 0) throw new Error(`${command} failed (${result.status ?? result.signal}).${capture ? `\n${result.stderr}` : ''}`)
  return result.stdout?.trim()
}

function cargo(args, crate = manifest) {
  const [command, ...rest] = args
  const buildTarget = crate === domainManifest ? join(target, 'restoration') : target
  return run('cargo', [command, '--manifest-path', crate, ...rest], false, buildTarget)
}

function buildNative() {
  validateAssets()
  cargo(['build', '--locked', '--release', '--bin', 'ecosim-bevy'])
  return join(target, 'release', process.platform === 'win32' ? 'ecosim-bevy.exe' : 'ecosim-bevy')
}

function validateAssets() {
  return requiredModels.map(name => inspectGlb(join(root, 'assets/landscape', `${name}.glb`)))
}

function packageAssets(output) {
  const assets = validateAssets()
  const destination = join(output, 'assets/landscape')
  mkdirSync(destination, { recursive: true })
  for (const name of requiredModels) {
    copyFileSync(join(root, 'assets/landscape', `${name}.glb`), join(destination, `${name}.glb`))
  }
  copyFileSync(join(root, 'rust/ecosim-bevy/ASSETS.md'), join(output, 'ASSET_NOTICES.md'))
  writeFileSync(join(output, 'assets/manifest.json'), JSON.stringify({ format: 'glTF 2.0', original: true, assets }, null, 2) + '\n')
  return assets
}

function bindgenCli() {
  const lock = readFileSync(join(dirname(manifest), 'Cargo.lock'), 'utf8')
  const version = lock.match(/name = "wasm-bindgen"\r?\nversion = "([^"]+)"/)?.[1]
  if (!version) throw new Error('The application Cargo.lock does not pin wasm-bindgen.')
  const name = process.platform === 'win32' ? 'wasm-bindgen.exe' : 'wasm-bindgen'
  const local = join(process.env.CARGO_HOME || join(homedir(), '.cargo'), 'bin', name)
  const command = process.env.WASM_BINDGEN_CLI || (existsSync(local) ? local : name)
  const install = `cargo install wasm-bindgen-cli --version ${version} --locked`
  let actual
  try { actual = run(command, ['--version'], true) } catch {
    throw new Error(`The Bevy web build needs wasm-bindgen CLI ${version}. Install it with: ${install}`)
  }
  if (actual !== `wasm-bindgen ${version}`) {
    throw new Error(`Found ${actual}; expected wasm-bindgen ${version}. Run: ${install} --force`)
  }
  return command
}

try {
  switch (mode) {
    case 'dev':
      validateAssets()
      cargo(['run', '--locked', '--bin', 'ecosim-bevy'])
      break
    case 'native':
      console.log(`Native executable: ${buildNative()}`)
      break
    case 'web': {
      validateAssets()
      const bindgen = bindgenCli()
      cargo(['build', '--locked', '--release', '--target', 'wasm32-unknown-unknown', '--bin', 'ecosim-bevy'])
      const output = join(root, 'dist/bevy-web')
      mkdirSync(output, { recursive: true })
      run(bindgen, [join(target, 'wasm32-unknown-unknown/release/ecosim-bevy.wasm'), '--target', 'web', '--out-dir', output, '--out-name', 'ecosim', '--remove-name-section', '--remove-producers-section'])
      copyFileSync(join(root, 'rust/ecosim-bevy/web/index.html'), join(output, 'index.html'))
      packageAssets(output)
      console.log(`Browser build: ${output}\nPreview with npm run preview:bevy`)
      break
    }
    case 'package': {
      const executable = buildNative()
      const host = run('rustc', ['-vV'], true)?.match(/^host: (.+)$/m)?.[1]
      if (!host) throw new Error('Could not identify the native build target.')
      const output = join(root, 'dist/bevy-native', host)
      mkdirSync(output, { recursive: true })
      const filename = process.platform === 'win32' ? 'ecosim-bevy.exe' : 'ecosim-bevy'
      copyFileSync(executable, join(output, filename))
      copyFileSync(join(root, 'rust/ecosim-bevy/FONT_LICENSE.txt'), join(output, 'FONT_LICENSE.txt'))
      const assets = packageAssets(output)
      writeFileSync(join(output, 'package.json'), JSON.stringify({
        name: 'ecosim-restoration', version: '0.1.0', target: host,
        executable: filename, steamworks: false, assetDirectory: 'assets', models: assets.length,
      }, null, 2) + '\n')
      writeFileSync(join(output, 'README.txt'), `EcoSim 3D restoration sandbox\n\nLaunch ${filename} to play.\nKeep the included assets directory beside the executable; it contains the landscape and wildlife models.\nThe game resolves these assets beside the executable and can run from another working directory.\nSteam depot upload, app IDs, signing, and store publication are separate release steps.\nSee RESTORATION_DEVELOPMENT_GUIDE.md in the source repository for release requirements.\n`)
      console.log(`Native distribution folder: ${output}`)
      break
    }
    case 'test':
      validateAssets()
      cargo(['test', '--locked', '--release'], domainManifest)
      cargo(['test', '--locked', '--release'])
      cargo(['run', '--locked', '--release', '--bin', 'ecosim-bevy', '--', '--headless-smoke'])
      break
    case 'check':
      for (const crate of [domainManifest, manifest]) {
        cargo(['fmt', '--check'], crate)
        run('cargo', ['clippy', '--locked', '--manifest-path', crate, '--all-targets', '--', '-D', 'warnings'], false, crate === domainManifest ? join(target, 'restoration') : target)
      }
      break
    default:
      throw new Error('Usage: node scripts/bevy.mjs dev|native|web|package|test|check')
  }
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error))
  process.exitCode = 1
}
