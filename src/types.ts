export type EndpointType = 'localwp' | 'ssh' | 'coolify';
export interface Endpoint { id: string; name: string; type: EndpointType; sitePath?: string; host?: string; port?: number; user?: string; wpPath?: string; apiUrl?: string; resourceUuid?: string; createdAt: string; }
export interface Capability { available: boolean; message: string; wpCli: boolean; rsync: boolean; writable: boolean; }
export interface Backup { id: string; createdAt: string; endpointId: string; path: string; sizeBytes: number; contents: string[]; sourceUrl?: string; }
export type JobPhase = 'draft' | 'planned' | 'preflighted' | 'snapshotted' | 'transferring' | 'restoring' | 'transforming' | 'verifying' | 'completed' | 'failed' | 'rolling_back' | 'rolled_back';
export interface JobEvent { at: string; phase: JobPhase; message: string; }
export interface Job { id: string; sourceId: string; destinationId: string; dryRun: boolean; phase: JobPhase; createdAt: string; updatedAt: string; progress: number; events: JobEvent[]; error?: string; }
export interface MigrationRequest { sourceId: string; destinationId: string; oldUrl: string; newUrl: string; includeDatabase: boolean; includeContent: boolean; mirrorDelete: boolean; dryRun: boolean; }
