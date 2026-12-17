# ohaklab-inventory

A lightweight equipment inventory & warranty tracking service built with **Rust (Axum)** and **SQLite (SQLx)**.

## Features

- Equipment CRUD API (`name`, `brand`, `serial_no`, `category`, `in_use`, `purchasing_date`, `warranty_till_date`, `purchasing_shop`, `remarks`)
- Automatic warranty status calculation (`active`, `expiring_soon` ≤ 30 days, `expired`, `unknown`, `invalid_date`) with `days_left`
- SQLite persistence with WAL mode enabled (`/data/inventory.db`)
- Multi-stage Docker build (`rust:1.83-bookworm` → `debian:bookworm-slim`)
- Kubernetes / k3s manifests using `longhorn-retain` PVC and MetalLB `LoadBalancer`

## API Endpoints

| Method | Path | Description |
|---|---|---|
| `GET` | `/healthz` | Health check (`ok`) |
| `GET` | `/api/equipment` | List all equipment with computed `warranty_status` & `days_left` |
| `POST` | `/api/equipment` | Create a new equipment record (returns `201 Created` with `{"id": <id>}`) |
| `GET` | `/api/equipment/{id}` | Get single equipment record by ID |
| `DELETE` | `/api/equipment/{id}` | Delete equipment record by ID (`204 No Content`) |

### Example Request

```bash
curl -X POST http://localhost:3000/api/equipment \
  -H "Content-Type: application/json" \
  -d '{
    "name": "Proxmox Node 1",
    "brand": "Minisforum",
    "serial_no": "SN-PVE1-001",
    "category": "server",
    "in_use": true,
    "purchasing_date": "2026-01-15",
    "warranty_till_date": "2027-01-15",
    "purchasing_shop": "Official Store",
    "remarks": "Primary k3s host"
  }'
```

## Environment Variables

| Variable | Default | Description |
|---|---|---|
| `DATABASE_URL` | `sqlite:///data/inventory.db?mode=rwc` | SQLite connection string |
| `RUST_LOG` | `info` | `tracing-subscriber` log level |

## Docker Build & Run

```bash
docker build -t ghcr.io/khkwok-ag/ohaklab-inventory:0.1.0 .
docker run -d --name ohaklab-inventory -p 3000:3000 -v $(pwd)/data:/data ghcr.io/khkwok-ag/ohaklab-inventory:0.1.0
```

## Kubernetes (k3s) Deployment

Manifests are in `k3s/` (namespace `ohaklab-inventory`, `longhorn-retain` 2Gi PVC, MetalLB `10.10.20.158`, port `80` → `3000`).
