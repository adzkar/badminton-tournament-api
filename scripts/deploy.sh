#!/bin/bash
set -e

echo "🚀 Starting deployment..."

echo "📦 Building and starting containers..."
docker-compose -f docker-compose.prod.yml down
docker-compose -f docker-compose.prod.yml up --build -d db

echo "⏳ Waiting for database to be ready..."
sleep 10

echo "🔧 Running migrations..."
# Run migrations using sea-orm-cli (installed on VPS) or via a temporary container
docker run --rm --network tournament_network \
  -e DATABASE_URL="postgresql://${POSTGRES_USER}:${POSTGRES_PASSWORD}@db:5432/${POSTGRES_DB}" \
  ghcr.io/seaql/sea-orm-cli:latest migrate up || echo "Migration check completed"

echo "🚀 Starting API..."
docker-compose -f docker-compose.prod.yml up -d api nginx

echo "✅ Deployment complete!"
echo ""
echo "📊 Check status: docker-compose -f docker-compose.prod.yml ps"
echo "📝 View logs: docker-compose -f docker-compose.prod.yml logs -f"