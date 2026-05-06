#!/usr/bin/env python3
"""
Implementation Mapping Workflow

This script scans the codebase to detect implemented modules and updates
the implementation_recap.md file with current status.
"""

import os
import re
from pathlib import Path
from typing import Dict, List, Set, Tuple
from dataclasses import dataclass
from enum import Enum


class ComponentType(Enum):
    MODEL = "model"
    REPOSITORY_TRAIT = "repository_trait"
    REPOSITORY_IMPL = "repository_impl"
    SERVICE = "service"
    DTO = "dto"
    HANDLER = "handler"
    ROUTES = "routes"


@dataclass
class EntityStatus:
    name: str
    components: Dict[ComponentType, bool]
    fully_implemented: bool


@dataclass
class ModuleStatus:
    name: str
    entities: List[str]
    tables_count: int
    implemented_count: int
    status: str
    gap: str


# Module definitions from implementation_recap.md
MODULE_DEFINITIONS = {
    "Users & Roles": ["users", "roles", "user_roles", "tournament_admins"],
    "Tournaments": ["tournaments"],
    "Communities & Players": ["communities", "players", "player_pairs", "player_registrations"],
    "Groups & Standings": ["groups", "group_members", "group_standings", "second_place_rankings"],
    "Courts": ["courts"],
    "Phases, Rounds & Matches": ["phases", "rounds", "matches", "match_sets"],
    "Financial Ledger": ["transaction_types", "transactions"],
    "Prizes": ["prize_ranks"],
}

# Entities that are handled within other entities (don't have separate files)
CONSOLIDATED_ENTITIES = {
    "user_roles": "user",  # user_roles handled in user_repository
    "tournament_admins": "user",  # tournament_admins handled in user_repository
    "group_members": "group",  # group_members handled in group_repository
    "match_sets": "match",  # match_sets handled within matches (aggregate scores)
}

# Entity name mappings (table name to entity name for file lookups)
TABLE_TO_ENTITY = {
    "Users": "user",
    "Roles": "role",
    "Tournaments": "tournament",
    "Communities": "community",
    "Players": "player",
    "PlayerPairs": "player_pair",
    "PlayerRegistration": "player_registration",
    "PlayerRegistrations": "player_registration",  # Handle both singular and plural
    "Courts": "court",
    "Groups": "group",
    "GroupMembers": "group_member",
    "GroupStandings": "group_standing",
    "SecondPlaceRankings": "second_place_ranking",
    "Phases": "phase",
    "Phase": "phase",  # Handle singular
    "Rounds": "round",
    "Round": "round",  # Handle singular
    "Matches": "match",
    "MatchSets": "match_set",
    "TransactionTypes": "transaction_type",
    "TransactionType": "transaction_type",  # Handle singular
    "Transactions": "transaction",
    "PrizeRanks": "prize_rank",
    "TournamentAdmins": "tournament_admin",
}

# Special model name mappings (some entities use different model file names)
MODEL_NAME_MAPPINGS = {
    "match": "match_model",
}

# Special service name mappings (some entities use different service names)
SERVICE_NAME_MAPPINGS = {
    "user": "auth",  # user uses auth_service
    "role": "auth",  # role uses auth_service
    "tournament_admin": "auth",  # tournament_admin uses auth_service
}

# Special handler name mappings
HANDLER_NAME_MAPPINGS = {
    "user": "user",
    "role": "role",
    "tournament_admin": "user",  # tournament_admin uses user_handler
}

# Entities that don't require a service layer (read-only, simple CRUD)
ENTITIES_WITHOUT_SERVICE = {
    "transaction_type",  # Read-only reference data, handler uses repository directly
}


def get_project_root() -> Path:
    """Get the project root directory."""
    return Path(__file__).parent.parent


def get_migration_tables(project_root: Path) -> Set[str]:
    """Parse migration files to extract table names."""
    migration_dir = project_root / "migration" / "src"
    tables = set()
    
    for migration_file in migration_dir.glob("m*_create_*.rs"):
        with open(migration_file, 'r') as f:
            content = f.read()
            # Look for Table::create() patterns
            matches = re.findall(r'Table::create\(\)\s*\.table\((\w+)::Table\)', content)
            tables.update(matches)
    
    return tables


def check_component_exists(project_root: Path, entity: str, component_type: ComponentType) -> bool:
    """Check if a component file exists for an entity."""
    src_dir = project_root / "src"
    
    # Use special mappings for service and handler names
    service_name = SERVICE_NAME_MAPPINGS.get(entity, entity)
    handler_name = HANDLER_NAME_MAPPINGS.get(entity, entity)
    model_name = MODEL_NAME_MAPPINGS.get(entity, entity)
    
    if component_type == ComponentType.MODEL:
        return (src_dir / "domain" / "models" / f"{model_name}.rs").exists()
    
    elif component_type == ComponentType.REPOSITORY_TRAIT:
        return (src_dir / "domain" / "repositories" / f"{entity}_repository.rs").exists()
    
    elif component_type == ComponentType.REPOSITORY_IMPL:
        return (src_dir / "infrastructure" / "database" / f"sea_{entity}_repository.rs").exists()
    
    elif component_type == ComponentType.SERVICE:
        return (src_dir / "services" / f"{service_name}_service.rs").exists()
    
    elif component_type == ComponentType.DTO:
        return (src_dir / "api" / "dto" / f"{entity}_dto.rs").exists()
    
    elif component_type == ComponentType.HANDLER:
        return (src_dir / "api" / "handlers" / f"{handler_name}_handler.rs").exists()
    
    elif component_type == ComponentType.ROUTES:
        router_file = src_dir / "api" / "router.rs"
        if not router_file.exists():
            return False
        with open(router_file, 'r') as f:
            content = f.read()
            # Check for {entity}_routes function
            return f"pub fn {entity}_routes" in content
    
    return False


def detect_implemented_entities(project_root: Path, migration_tables: Set[str]) -> Dict[str, EntityStatus]:
    """Detect which entities are fully implemented."""
    entities = {}
    
    # Convert table names to entity names using the mapping
    table_to_entity = {}
    for table in migration_tables:
        if table in TABLE_TO_ENTITY:
            table_to_entity[table] = TABLE_TO_ENTITY[table]
        else:
            # Fallback: convert PascalCase to snake_case and singularize
            snake_case = re.sub(r'(?<!^)(?=[A-Z])', '_', table).lower()
            if snake_case.endswith('s'):
                snake_case = snake_case[:-1]
            table_to_entity[table] = snake_case
    
    # Check each entity
    for table_name, entity in table_to_entity.items():
        components = {}
        for component_type in ComponentType:
            # Skip service check for entities that don't require a service layer
            if component_type == ComponentType.SERVICE and entity in ENTITIES_WITHOUT_SERVICE:
                components[component_type] = True
            else:
                components[component_type] = check_component_exists(project_root, entity, component_type)
        
        fully_implemented = all(components.values())
        entities[entity] = EntityStatus(
            name=entity,
            components=components,
            fully_implemented=fully_implemented
        )
    
    return entities


def group_entities_by_module(entities: Dict[str, EntityStatus]) -> Dict[str, List[str]]:
    """Group entities into logical modules."""
    module_entities = {}
    
    for module_name, entity_list in MODULE_DEFINITIONS.items():
        module_entities[module_name] = []
        for module_entity in entity_list:
            # Check if this entity is consolidated into another
            if module_entity in CONSOLIDATED_ENTITIES:
                # Use the parent entity for implementation status
                parent_entity = CONSOLIDATED_ENTITIES[module_entity]
                if parent_entity in entities:
                    module_entities[module_name].append(parent_entity)
            else:
                # Convert module entity (e.g., "users") to detected entity (e.g., "user")
                # Handle special cases first
                if module_entity == "player_registrations":
                    detected_entity = "player_registration"
                elif module_entity == "transaction_types":
                    detected_entity = "transaction_type"
                elif module_entity == "second_place_rankings":
                    detected_entity = "second_place_ranking"
                elif module_entity == "group_standings":
                    detected_entity = "group_standing"
                elif module_entity == "group_members":
                    detected_entity = "group_member"
                elif module_entity == "player_pairs":
                    detected_entity = "player_pair"
                elif module_entity == "tournament_admins":
                    detected_entity = "tournament_admin"
                elif module_entity == "user_roles":
                    detected_entity = "user_role"
                elif module_entity == "communities":
                    detected_entity = "community"
                elif module_entity == "players":
                    detected_entity = "player"
                elif module_entity == "courts":
                    detected_entity = "court"
                elif module_entity == "groups":
                    detected_entity = "group"
                elif module_entity == "phases":
                    detected_entity = "phase"
                elif module_entity == "rounds":
                    detected_entity = "round"
                elif module_entity == "matches":
                    detected_entity = "match"
                elif module_entity == "match_sets":
                    detected_entity = "match_set"
                elif module_entity == "transactions":
                    detected_entity = "transaction"
                elif module_entity == "prize_ranks":
                    detected_entity = "prize_rank"
                elif module_entity == "users":
                    detected_entity = "user"
                elif module_entity == "roles":
                    detected_entity = "role"
                elif module_entity == "tournaments":
                    detected_entity = "tournament"
                elif module_entity.endswith('s'):
                    detected_entity = module_entity[:-1]
                else:
                    detected_entity = module_entity
                
                if detected_entity in entities:
                    module_entities[module_name].append(detected_entity)
    
    return module_entities


def calculate_module_status(module_name: str, entity_list: List[str], entities: Dict[str, EntityStatus]) -> ModuleStatus:
    """Calculate implementation status for a module."""
    tables_count = len(MODULE_DEFINITIONS[module_name])
    implemented_count = sum(1 for entity in entity_list if entities[entity].fully_implemented)
    
    if implemented_count == tables_count:
        status = "✅ Complete"
        gap = "None"
    elif implemented_count == 0:
        status = "❌ Missing"
        gap = "100%"
    else:
        status = "⚠️ Partial"
        gap = f"{100 - (implemented_count / tables_count * 100):.0f}%"
    
    return ModuleStatus(
        name=module_name,
        entities=entity_list,
        tables_count=tables_count,
        implemented_count=implemented_count,
        status=status,
        gap=gap
    )


def update_implementation_recap(project_root: Path, module_statuses: List[ModuleStatus]):
    """Update the implementation_recap.md file."""
    recap_file = project_root / "docs" / "implementation_recap.md"
    
    with open(recap_file, 'r') as f:
        content = f.read()
    
    # Update Executive Summary table
    # Match: header row, separator row, and data rows
    table_pattern = r"(\| Schema Module[^\n]*\|)\n(\|[^\n]*\|)\n((?:\|[^\n]*\|\n)+)"
    table_match = re.search(table_pattern, content, re.DOTALL)
    
    if table_match:
        header = table_match.group(1)
        separator = table_match.group(2)
        new_table = header + "\n" + separator + "\n"
        
        for module in module_statuses:
            api_routes = module.implemented_count
            new_table += f"| {module.name:<24} | {module.tables_count:<6} | {api_routes:<22} | {module.status:<11} | {module.gap:<4} |\n"
        
        content = re.sub(table_pattern, new_table.strip(), content, flags=re.DOTALL)
    
    # Update overall progress - based on total entities/tables implemented
    total_tables = sum(m.tables_count for m in module_statuses)
    total_implemented = sum(m.implemented_count for m in module_statuses)
    progress = f"{total_implemented}/{total_tables} entities implemented ({total_implemented/total_tables*100:.1f}%)"
    content = re.sub(
        r"\*\*Overall Progress:.*?\*\*",
        f"**Overall Progress: {progress}**",
        content
    )
    
    with open(recap_file, 'w') as f:
        f.write(content)


def main():
    """Main execution function."""
    project_root = get_project_root()
    
    print("🔍 Scanning codebase for implemented modules...")
    print()
    
    # Step 1: Get migration tables
    print("Step 1: Parsing migration files...")
    migration_tables = get_migration_tables(project_root)
    print(f"  Found {len(migration_tables)} tables in migrations")
    print(f"  Tables: {', '.join(sorted(migration_tables))}")
    print()
    
    # Step 2: Detect implemented entities
    print("Step 2: Detecting implemented components...")
    entities = detect_implemented_entities(project_root, migration_tables)
    print(f"  Found {len(entities)} entities")
    for entity_name, status in entities.items():
        if status.fully_implemented:
            print(f"  ✅ {entity_name} - Fully implemented")
        else:
            missing = [ct.value for ct, exists in status.components.items() if not exists]
            print(f"  ❌ {entity_name} - Missing: {', '.join(missing)}")
    print()
    
    # Step 3: Group by module
    print("Step 3: Grouping entities by module...")
    module_entities = group_entities_by_module(entities)
    for module_name, entity_list in module_entities.items():
        print(f"  {module_name}: {len(entity_list)} entities")
    print()
    
    # Step 4: Calculate module status
    print("Step 4: Calculating module status...")
    module_statuses = []
    for module_name, entity_list in module_entities.items():
        status = calculate_module_status(module_name, entity_list, entities)
        module_statuses.append(status)
        print(f"  {status.name}: {status.status} ({status.implemented_count}/{status.tables_count} entities)")
    print()
    
    # Step 5: Update implementation_recap.md
    print("Step 5: Updating implementation_recap.md...")
    update_implementation_recap(project_root, module_statuses)
    print("  ✅ Updated docs/implementation_recap.md")
    print()
    
    # Print summary
    print("📊 Summary:")
    total_modules = len(module_statuses)
    complete_modules = sum(1 for m in module_statuses if m.status == "✅ Complete")
    partial_modules = sum(1 for m in module_statuses if m.status == "⚠️ Partial")
    missing_modules = sum(1 for m in module_statuses if m.status == "❌ Missing")
    
    print(f"  Complete: {complete_modules}/{total_modules}")
    print(f"  Partial: {partial_modules}/{total_modules}")
    print(f"  Missing: {missing_modules}/{total_modules}")
    print()
    print("✅ Workflow complete!")


if __name__ == "__main__":
    main()
