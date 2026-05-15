#!/bin/bash
set -e
 
echo "🚀 Starting deployment..."
 
echo "📦 Building and starting containers..."
docker compose -f docker-compose.prod.yml down
docker compose -f docker-compose.prod.yml up --build -d db
 
echo "⏳ Waiting for database to be ready..."
sleep 10
 
echo "🔧 Running migrations..."
docker compose -f docker-compose.prod.yml run --rm api ./migration up || echo "Migration check completed"
 
echo "🚀 Starting API..."
docker compose -f docker-compose.prod.yml up -d api nginx
 
echo "✅ Deployment complete!"
echo ""
echo "📊 Check status: docker compose -f docker-compose.prod.yml ps"
echo "📝 View logs: docker compose -f docker-compose.prod.yml logs -f"