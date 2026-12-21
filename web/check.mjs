import {copyFileSync, existsSync, mkdirSync, readdirSync, statSync} from 'node:fs'
import {resolve} from 'node:path'
import {spawnSync} from 'node:child_process'

// TypeScript 7 on Windows can normalize long executable paths to //?/ and lose its bundled declarations.
const root=resolve('node_modules/@typescript/typescript-win32-'+process.arch+'/lib')
let exe=process.execPath, args=['node_modules/typescript/bin/tsc','--noEmit']
if (process.platform==='win32' && root.length>225 && existsSync(root+'/tsc.exe')) {
  const target=resolve('node_modules/.tsc')
  mkdirSync(target,{recursive:true})
  for (const file of readdirSync(root)) {
    if (!file.endsWith('.d.ts') && file!=='tsc.exe') continue
    const src=root+'/'+file, dst=target+'/'+file
    if (!existsSync(dst)||statSync(src).mtimeMs>statSync(dst).mtimeMs||statSync(src).size!==statSync(dst).size)
      copyFileSync(src,dst)
  }
  exe=target+'/tsc.exe'
  args=['--noEmit']
}
const result=spawnSync(exe,args,{stdio:'inherit',windowsHide:true,timeout:300000})
if (result.error) throw result.error
process.exitCode=result.status??1
