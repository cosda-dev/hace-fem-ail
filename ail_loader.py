# 🧠 AIL LOADER - Alliance Intent Language loader
import yaml
from pathlib import Path
from typing import Dict, Any, Optional

class AILoader:
    """Load and parse .ail files"""
    
    def __init__(self, base_path: str = "t:/hace/partners/alliex/brain/sdm"):
        self.base_path = Path(base_path)
    
    def load(self, ail_path: str) -> Dict[str, Any]:
        """Load AIL file - format: YAML + markdown sections"""
        full_path = self.base_path / ail_path
        
        with open(full_path, 'r', encoding='utf-8') as f:
            content = f.read()
        
        # Split by ---
        parts = content.split('---')
        
        # Parse YAML config
        config = {}
        if len(parts) > 1:
            config = yaml.safe_load(parts[1])
        
        # Parse markdown content
        intent_text = parts[0] if len(parts) > 2 else (parts[1] if len(parts) > 1 else content)
        
        return {
            "config": config or {},
            "intent": intent_text.strip(),
            "source": str(ail_path)
        }
    
    def get_pool_config(self, ail_path: str) -> Dict[str, Any]:
        """Get pool-specific config from AIL"""
        data = self.load(ail_path)
        config = data.get("config", {})
        
        # Extract alliance info
        alliance = config.get("alliance", {})
        brain_query = alliance.get("brain_query", {})
        
        return {
            "tags": brain_query.get("tags", []),
            "strategy": brain_query.get("strategy", "random"),
            "skills": alliance.get("skills", []),
            "rules": alliance.get("rules", []),
            "knowledges": alliance.get("knowledges", [])
        }

# Singleton
_loader = AILoader()

def load_ail(ail_path: str) -> Dict[str, Any]:
    return _loader.load(ail_path)

def get_alliance_config(ail_path: str) -> Dict[str, Any]:
    return _loader.get_pool_config(ail_path)