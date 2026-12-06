response = call_tool("catalogue_offers", {"family": "fixture-seal"})
requested = 6
rows = []
for offer in response["offers"]:
    size = offer["kits_per_pack"]
    minimum = offer["minimum_packs"]
    packs = max(minimum, (requested + size - 1) // size)
    delivered = packs * size
    rows.append({
        "id": offer["id"],
        "revision": offer["revision"],
        "packs": packs,
        "delivered_kits": delivered,
        "overage": delivered - requested,
        "total_minor": packs * offer["price_per_pack_minor"],
    })
{"type": "final_result", "value": rows}
