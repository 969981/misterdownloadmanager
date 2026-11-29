// Builds target/extension/mdm-chromium.crx (CRX3) and target/extension/mdm-chromium.id from
// target/extension/mdm-chrome-store.zip so Chromium forks that accept external registry CRX
// packages (such as Helium on Windows) can offer the bundled extension automatically.
import {
  createHash,
  createPrivateKey,
  createPublicKey,
  createSign,
  generateKeyPairSync,
} from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";

const out = new URL("../../target/extension/", import.meta.url);
const keyPath = new URL(".crx-key.der", out);
const zipPath = new URL("mdm-chrome-store.zip", out);
const crxPath = new URL("mdm-chromium.crx", out);
const idPath = new URL("mdm-chromium.id", out);

let privateDer;
let publicDer;
if (existsSync(keyPath)) {
  privateDer = readFileSync(keyPath);
  const privObj = createPrivateKey({ key: privateDer, format: "der", type: "pkcs8" });
  publicDer = createPublicKey(privObj).export({ format: "der", type: "spki" });
} else {
  const pair = generateKeyPairSync("rsa", {
    modulusLength: 2048,
    publicKeyEncoding: { type: "spki", format: "der" },
    privateKeyEncoding: { type: "pkcs8", format: "der" },
  });
  publicDer = pair.publicKey;
  privateDer = pair.privateKey;
  writeFileSync(keyPath, privateDer);
}

const crxIdBytes = createHash("sha256").update(publicDer).digest().subarray(0, 16);
const crxId = [...crxIdBytes]
  .flatMap((b) => [b >> 4, b & 0x0f])
  .map((n) => String.fromCharCode(97 + n))
  .join("");

const varint = (n) => {
  const bytes = [];
  let v = n >>> 0;
  while (v >= 0x80) {
    bytes.push((v & 0x7f) | 0x80);
    v >>>= 7;
  }
  bytes.push(v);
  return Buffer.from(bytes);
};

const fieldBytes = (fieldNumber, payload) =>
  Buffer.concat([varint((fieldNumber << 3) | 2), varint(payload.length), payload]);

const zipBytes = readFileSync(zipPath);
const signedHeaderData = fieldBytes(1, crxIdBytes);
const signedLen = Buffer.alloc(4);
signedLen.writeUInt32LE(signedHeaderData.length, 0);

const signer = createSign("RSA-SHA256");
signer.update(Buffer.from("CRX3 SignedData\0", "utf8"));
signer.update(signedLen);
signer.update(signedHeaderData);
signer.update(zipBytes);
const signature = signer.sign({ key: privateDer, format: "der", type: "pkcs8" });

const proof = Buffer.concat([fieldBytes(1, publicDer), fieldBytes(2, signature)]);
const header = Buffer.concat([fieldBytes(2, proof), fieldBytes(10000, signedHeaderData)]);

const prefix = Buffer.alloc(12);
prefix.write("Cr24", 0, 4, "ascii");
prefix.writeUInt32LE(3, 4);
prefix.writeUInt32LE(header.length, 8);

writeFileSync(crxPath, Buffer.concat([prefix, header, zipBytes]));
writeFileSync(idPath, `${crxId}\n`, "utf8");
