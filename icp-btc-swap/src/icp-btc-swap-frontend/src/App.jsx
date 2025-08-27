import React, { useState } from "react";
import { HttpAgent, Actor } from "@dfinity/agent";


// Simple frontend that connects to Plug (if available) or uses local identity.
// It expects the user to set CANISTER_IDS in window.__CANISTER_IDS__
// See README for steps to generate candid JS and set canister ids.

function App() {
  const [connected, setConnected] = useState(false);
  const [principal, setPrincipal] = useState(null);
  const [log, setLog] = useState([]);

  function appendLog(s) { setLog(l => [s, ...l]); }

  async function connectPlug() {
    if (window.ic?.plug) {
      try {
        await window.ic.plug.requestConnect({ whitelist: [] });
        const pr = await window.ic.plug.agent.getPrincipal();
        setPrincipal(pr.toString());
        setConnected(true);
        appendLog("Connected to Plug: " + pr.toString());
      } catch (e) {
        appendLog("Plug connect error: " + e.toString());
      }
    } else {
      appendLog("Plug not found. Install Plug browser extension and reload.");
    }
  }

  async function createPool() {
    try {
      const swapCanister = window.__CANISTER_IDS__.swap;
      if (!swapCanister) { appendLog("Set canister ids in window.__CANISTER_IDS__"); return; }
      // create an agent using Plug if available, otherwise anonymous HttpAgent
      const agent = window.ic?.plug ? window.ic.plug.agent : new HttpAgent({ host: "http://127.0.0.1:4943" });
      const actor = Actor.createActor(swap_idl, { agent, canisterId: swapCanister });
      // Example token records: user must replace with actual ledger principals
      const tA = { ledger: Principal.fromText(window.__CANISTER_IDS__.tokenA), symbol: "TKA", decimals: 8 };
      const tB = { ledger: Principal.fromText(window.__CANISTER_IDS__.tokenB), symbol: "TKB", decimals: 8 };
      const res = await actor.create_pool(tA, tB, 30);
      appendLog("Pool created id: " + res.toString());
    } catch (e) {
      appendLog("createPool error: " + e.toString());
    }
  }

  return (
    <div style={{ fontFamily: 'Arial, sans-serif', padding: 20 }}>
      <h1>ICP Swap — Frontend (Demo)</h1>
      <p>Connect with Plug (recommended) or run locally with dfx.</p>
      <div style={{ marginBottom: 10 }}>
        {!connected ? <button onClick={connectPlug}>Connect Plug</button> : <b>Connected: {principal}</b>}
      </div>
      <div style={{ marginBottom: 10 }}>
        <button onClick={createPool}>Create Pool (demo)</button>
      </div>
      <h3>Logs</h3>
      <div style={{ maxHeight: 300, overflow: 'auto', border: '1px solid #ddd', padding: 8 }}>
        {log.map((l,i) => <div key={i} style={{ marginBottom: 6 }}>{l}</div>)}
      </div>
    </div>
  );
}

export default App;