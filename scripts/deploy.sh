#!/bin/bash
set -e

echo "🚀 Starting deployment..."

# Update DATABASE_URL for Docker networking
export DATABASE_URL="postgresql://${POSTGRES_USER}:${POSTGRES_PASSWORD}@db:5432/${POSTGRES_DB}"

echo "📦 Building and starting containers..."
docker-compose -f docker-compose.prod.yml down
docker-compose -f docker-compose.prod.yml up --build -d

echo "⏳ Waiting for database to be ready..."
sleep 5

echo "🔧 Running migrations..."
docker-compose -f docker-compose.prod.yml exec -T api ./badminton-tournament-api migrate || echo "Migration completed or failed (check if already applied)"

echo "✅ Deployment complete!"
echo ""
echo "📊 Check status: docker-compose -f docker-compose.prod.yml ps"
echo "📝 View logs: docker-compose -f docker-compose.prod.yml logs -f"