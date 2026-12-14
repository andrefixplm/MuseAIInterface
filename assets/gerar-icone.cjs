// Na raiz, execute npm install --prefix target/icon-tools @resvg/resvg-js@2.6.2
// e node assets/gerar-icone.cjs. O build normal usa os arquivos já exportados.
const {Resvg} = require('../target/icon-tools/node_modules/@resvg/resvg-js')
const fs = require('node:fs')
process.chdir(__dirname)
const source = fs.readFileSync('nexo.svg')
const render = value => new Resvg(source, {fitTo:{mode:'width',value}}).render().asPng()
const sizes = [16,20,24,32,40,48,64,96,128,256]
const header = Buffer.alloc(6 + 16 * sizes.length)
header.writeUInt16LE(1,2)
header.writeUInt16LE(sizes.length,4)
let offset = header.length
const data = sizes.map((size,i)=>{
  const png = render(size), k=6+i*16
  header[k]=header[k+1]=size%256
  header.writeUInt16LE(1,k+4)
  header.writeUInt16LE(32,k+6)
  header.writeUInt32LE(png.length,k+8)
  header.writeUInt32LE(offset,k+12)
  offset+=png.length
  return png
})
fs.writeFileSync('nexo.ico',Buffer.concat([header,...data]))
fs.writeFileSync('nexo.png',data.at(-1))
