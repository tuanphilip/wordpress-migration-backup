import { useEffect, useMemo, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { api } from './api';
import type { Backup, Capability, Endpoint, EndpointType, Job, MigrationRequest } from './types';
import './styles.css';

const uid = () => crypto.randomUUID();
const now = () => new Date().toISOString();
const initialEndpoint = (): Endpoint => ({ id: uid(), name: '', type: 'ssh', host: '', port: 22, user: '', wpPath: '', createdAt: now() });

function App() {
  const [tab, setTab] = useState<'sites' | 'migrate' | 'backups' | 'jobs'>('sites');
  const [endpoints, setEndpoints] = useState<Endpoint[]>([]);
  const [backups, setBackups] = useState<Backup[]>([]);
  const [jobs, setJobs] = useState<Job[]>([]);
  const [notice, setNotice] = useState('');
  const refresh = async () => { const [e, b, j] = await Promise.all([api.endpoints(), api.backups(), api.jobs()]); setEndpoints(e); setBackups(b); setJobs(j); };
  useEffect(() => { refresh().catch(showError); }, []);
  const showError = (error: unknown) => setNotice(`Lỗi: ${String(error)}`);
  const discover = async () => { try { const found = await api.discoverLocalwp(); setNotice(`Đã tìm thấy ${found.length} site LocalWP.`); await refresh(); } catch (e) { showError(e); } };
  const save = async (endpoint: Endpoint) => { try { await api.saveEndpoint(endpoint); setNotice('Đã lưu endpoint.'); await refresh(); } catch (e) { showError(e); } };
  return <main>
    <header><div><h1>WP Migration Backup</h1><p>Backup và migration WordPress an toàn qua LocalWP, SSH và Coolify.</p></div><span className="badge">MVP</span></header>
    <nav>{(['sites', 'migrate', 'backups', 'jobs'] as const).map(x => <button className={tab === x ? 'active' : ''} onClick={() => setTab(x)} key={x}>{({ sites: 'Sites', migrate: 'Migration', backups: 'Backups', jobs: 'Jobs' })[x]}</button>)}</nav>
    {notice && <div className="notice"><span>{notice}</span><button onClick={() => setNotice('')}>×</button></div>}
    {tab === 'sites' && <Sites endpoints={endpoints} onDiscover={discover} onSave={save} onDelete={async id => { await api.deleteEndpoint(id); await refresh(); }} onProbe={async id => { try { const c = await api.probe(id); setNotice(c.message); } catch (e) { showError(e); } }} />}
    {tab === 'migrate' && <Migration endpoints={endpoints} onRun={async r => { try { const job = await api.runMigration(r); setNotice(r.dryRun ? 'Dry-run đã hoàn tất.' : `Job ${job.id.slice(0, 8)} đã hoàn tất.`); await refresh(); setTab('jobs'); } catch (e) { showError(e); } }} />}
    {tab === 'backups' && <Backups backups={backups} endpoints={endpoints} onCreate={async id => { try { await api.createBackup(id); setNotice('Backup đã tạo.'); await refresh(); } catch (e) { showError(e); } }} />}
    {tab === 'jobs' && <Jobs jobs={jobs} onRollback={async id => { try { await api.rollback(id); setNotice('Rollback đã hoàn tất.'); await refresh(); } catch (e) { showError(e); } }} />}
  </main>;
}

function Sites({ endpoints, onDiscover, onSave, onDelete, onProbe }: { endpoints: Endpoint[]; onDiscover(): void; onSave(e: Endpoint): void; onDelete(id: string): void; onProbe(id: string): void }) {
  const [editing, setEditing] = useState<Endpoint | null>(null);
  return <section><div className="toolbar"><h2>Sites & endpoints</h2><button onClick={onDiscover}>Dò LocalWP</button><button className="primary" onClick={() => setEditing(initialEndpoint())}>Thêm endpoint</button></div>
  {editing && <EndpointForm value={editing} onCancel={() => setEditing(null)} onSave={e => { onSave(e); setEditing(null); }} />}
  <div className="grid">{endpoints.map(e => <article className="card" key={e.id}><div className="card-title"><h3>{e.name}</h3><span className="pill">{e.type}</span></div><p>{e.type === 'localwp' ? e.sitePath : `${e.user}@${e.host}:${e.port} · ${e.wpPath}`}</p><div className="actions"><button onClick={() => onProbe(e.id)}>Kiểm tra</button><button onClick={() => setEditing(e)}>Sửa</button><button className="danger" onClick={() => onDelete(e.id)}>Xóa</button></div></article>)}</div>
  {!endpoints.length && <p className="empty">Chưa có endpoint. Hãy dò LocalWP hoặc thêm kết nối SSH/Coolify.</p>}</section>;
}

function EndpointForm({ value, onSave, onCancel }: { value: Endpoint; onSave(e: Endpoint): void; onCancel(): void }) {
  const [e, setE] = useState(value); const field = (key: keyof Endpoint, label: string, type = 'text') => <label>{label}<input type={type} value={String(e[key] ?? '')} onChange={x => setE({ ...e, [key]: type === 'number' ? Number(x.target.value) : x.target.value })} /></label>;
  return <form className="panel" onSubmit={x => { x.preventDefault(); onSave(e); }}><h3>{value.name ? 'Sửa endpoint' : 'Endpoint mới'}</h3><div className="form-grid"><label>Tên<input required value={e.name} onChange={x => setE({ ...e, name: x.target.value })} /></label><label>Loại<select value={e.type} onChange={x => setE({ ...e, type: x.target.value as EndpointType })}><option value="ssh">SSH</option><option value="coolify">Coolify</option><option value="localwp">LocalWP</option></select></label>{e.type === 'localwp' ? field('sitePath', 'Thư mục site') : <>{field('host', 'Host')}{field('port', 'Port', 'number')}{field('user', 'User')}{field('wpPath', 'Đường dẫn WordPress')}{e.type === 'coolify' && <>{field('apiUrl', 'Coolify API URL')}{field('resourceUuid', 'Resource UUID')}</>}</>}</div><div className="actions"><button className="primary" type="submit">Lưu</button><button type="button" onClick={onCancel}>Hủy</button></div></form>;
}

function Migration({ endpoints, onRun }: { endpoints: Endpoint[]; onRun(r: MigrationRequest): void }) {
  const [sourceId, setSource] = useState(''); const [destinationId, setDestination] = useState(''); const [oldUrl, setOld] = useState(''); const [newUrl, setNew] = useState(''); const [database, setDatabase] = useState(true); const [content, setContent] = useState(true); const [deleteFiles, setDelete] = useState(false);
  const canRun = sourceId && destinationId && sourceId !== destinationId && (database || content);
  const run = (dryRun: boolean) => onRun({ sourceId, destinationId, oldUrl, newUrl, includeDatabase: database, includeContent: content, mirrorDelete: deleteFiles, dryRun });
  return <section><h2>Migration wizard</h2><div className="panel form-grid"><label>Nguồn<select value={sourceId} onChange={e => setSource(e.target.value)}><option value="">Chọn nguồn</option>{endpoints.map(e => <option value={e.id} key={e.id}>{e.name} ({e.type})</option>)}</select></label><label>Đích<select value={destinationId} onChange={e => setDestination(e.target.value)}><option value="">Chọn đích</option>{endpoints.map(e => <option value={e.id} key={e.id}>{e.name} ({e.type})</option>)}</select></label><label>URL cũ<input placeholder="https://old.example" value={oldUrl} onChange={e => setOld(e.target.value)} /></label><label>URL mới<input placeholder="https://new.example" value={newUrl} onChange={e => setNew(e.target.value)} /></label><label className="check"><input type="checkbox" checked={database} onChange={e => setDatabase(e.target.checked)} /> Database</label><label className="check"><input type="checkbox" checked={content} onChange={e => setContent(e.target.checked)} /> wp-content</label><label className="check warning"><input type="checkbox" checked={deleteFiles} onChange={e => setDelete(e.target.checked)} /> Mirror và xóa file thừa ở đích</label></div><p className="hint">Dry-run không ghi dữ liệu. Migration thật luôn tạo snapshot rollback trước khi restore.</p><div className="actions"><button disabled={!canRun} onClick={() => run(true)}>Chạy dry-run</button><button className="primary" disabled={!canRun} onClick={() => run(false)}>Migration thật</button></div></section>;
}

function Backups({ backups, endpoints, onCreate }: { backups: Backup[]; endpoints: Endpoint[]; onCreate(id: string): void }) { const [id, setId] = useState(''); return <section><div className="toolbar"><h2>Backups</h2><select value={id} onChange={e => setId(e.target.value)}><option value="">Chọn endpoint</option>{endpoints.map(e => <option value={e.id} key={e.id}>{e.name}</option>)}</select><button className="primary" disabled={!id} onClick={() => onCreate(id)}>Backup ngay</button></div><table><thead><tr><th>Thời gian</th><th>Nguồn</th><th>Nội dung</th><th>Đường dẫn</th></tr></thead><tbody>{backups.map(b => <tr key={b.id}><td>{new Date(b.createdAt).toLocaleString()}</td><td>{endpoints.find(e => e.id === b.endpointId)?.name ?? b.endpointId}</td><td>{b.contents.join(', ')}</td><td className="path">{b.path}</td></tr>)}</tbody></table>{!backups.length && <p className="empty">Chưa có backup.</p>}</section>; }
function Jobs({ jobs, onRollback }: { jobs: Job[]; onRollback(id: string): void }) { return <section><h2>Jobs</h2>{jobs.map(j => <article className="panel job" key={j.id}><div className="card-title"><strong>{j.id}</strong><span className="pill">{j.phase}</span></div><progress value={j.progress} max="100" /><p>{j.error || j.events.at(-1)?.message}</p><details><summary>Audit log ({j.events.length})</summary>{j.events.map((e, i) => <p className="log" key={i}>{e.at} · {e.phase} · {e.message}</p>)}</details>{j.phase === 'failed' && <button className="danger" onClick={() => onRollback(j.id)}>Rollback snapshot</button>}</article>)}{!jobs.length && <p className="empty">Chưa có job.</p>}</section>; }
createRoot(document.getElementById('root')!).render(<App />);
