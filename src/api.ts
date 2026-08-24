import { invoke } from '@tauri-apps/api/core';
import type { Backup, Capability, Endpoint, Job, MigrationRequest } from './types';

export const api = {
  endpoints: () => invoke<Endpoint[]>('list_endpoints'),
  saveEndpoint: (endpoint: Endpoint) => invoke<Endpoint>('save_endpoint', { endpoint }),
  deleteEndpoint: (id: string) => invoke<void>('delete_endpoint', { id }),
  discoverLocalwp: () => invoke<Endpoint[]>('discover_localwp'),
  probe: (id: string) => invoke<Capability>('probe_endpoint', { id }),
  backups: () => invoke<Backup[]>('list_backups'),
  createBackup: (endpointId: string) => invoke<Backup>('create_backup', { endpointId }),
  jobs: () => invoke<Job[]>('list_jobs'),
  runMigration: (request: MigrationRequest) => invoke<Job>('run_migration', { request }),
  rollback: (jobId: string) => invoke<Job>('rollback_job', { jobId })
};
