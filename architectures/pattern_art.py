"""Draw the same component map in three stages for each chapter."""
import heapq
import io
import json
from collections import Counter
from itertools import count, pairwise
from pathlib import Path

import pypdfium2 as pdfium
from reportlab.lib.colors import HexColor
from reportlab.lib.utils import simpleSplit
from reportlab.pdfbase.pdfmetrics import stringWidth
from reportlab.pdfgen import canvas

ROOT = Path(__file__).resolve().parent
PATTERNS = json.loads((ROOT / "chapter_patterns.json").read_text())
OUTPUT = ROOT / "artwork" / "patterns"
WIDTH, HALF_W, HALF_H = 408, 57, 18
STEP = 3
DIRS = ((3, 0), (0, 3), (-3, 0), (0, -3))
INK, WIRE = "#22393E", "#3C585C"
PAINT = {
    "actor": ("#E7F1EF", "#326766"),
    "record": ("#F1F5FA", "#50687B"),
    "gate": ("#FFF1DF", "#85613A"),
    "stop": ("#F4F2F0", "#74665C"),
}


def center(n):
    return 66 + 138 * n["x"], 54 + 78 * n["y"]


def bounds(n, padding=0):
    x, y = center(n)
    return (x-HALF_W-padding, y-HALF_H-padding,
            x+HALF_W+padding, y+HALF_H+padding)


def ports(n):
    x, y = center(n)
    return ((x+HALF_W, y), (x, y+HALF_H), (x-HALF_W, y), (x, y-HALF_H))


def add(a, b, factor=1):
    return a[0]+factor*b[0], a[1]+factor*b[1]


def segment(a, b):
    return tuple(sorted((a, b)))


def compress(points):
    result = []
    for point in points:
        if result and result[-1] == point:
            continue
        if len(result) >= 2:
            a, b = result[-2:]
            if a[0] == b[0] == point[0] or a[1] == b[1] == point[1]:
                result.pop()
        result.append(point)
    return result


def route_edges(spec):
    nodes = {n["id"]: n for n in spec["nodes"]}
    floor = max(center(n)[1] for n in nodes.values())+39
    blocked = set()
    for n in nodes.values():
        l,t,r,b = bounds(n,3)
        blocked.update((x,y) for x in range(l,r+1,STEP) for y in range(t,b+1,STEP))
    used = Counter()
    axes = {}
    taken_ports = Counter()
    paths = []
    forced = {"top":3, "under":1, "outerright":0, "outerleft":2}
    for e in spec["edges"]:
        src, dst = nodes[e["a"]], nodes[e["b"]]
        directions = (forced[e["route"]],) if e["route"] in forced else range(4)
        def pin(n, d, offset):
            ortho = (0, offset) if d % 2 == 0 else (offset, 0)
            return add(ports(n)[d], ortho)
        pins = [(d, offset) for d in directions
                for offset in ((0, -9, 9) if d % 2 == 0 else (0, -18, 18))]
        ends = {add(pin(dst,d,offset), DIRS[d], 2): (d,offset) for d,offset in pins}
        queue, best, parents = [], {}, {}
        salt = count()
        origins = {}
        def estimate(p):
            return min(abs(p[0]-q[0])+abs(p[1]-q[1]) for q in ends)
        for d,offset in pins:
            p = add(pin(src,d,offset), DIRS[d], 2)
            k = (p,d)
            cost = 180*taken_ports[(e["a"],d,offset)]+(11 if offset else 0)
            best[k], parents[k], origins[k] = cost, None, (d,offset)
            heapq.heappush(queue,(cost+estimate(p),next(salt),cost,k))
        winner, finish_cost = None, float("inf")
        while queue:
            bound,_,cost,state = heapq.heappop(queue)
            if bound >= finish_cost:
                break
            if cost != best[state]:
                continue
            p,d = state
            if p in ends and d != ends[p][0]:
                ed,off = ends[p]
                total = cost + (0 if d==(ed+2)%4 else 18) + 180*taken_ports[(e["b"],ed,off)] + (11 if off else 0)
                if total < finish_cost:
                    winner,finish_cost = state,total
            for nd, delta in enumerate(DIRS):
                if nd == (d+2)%4:
                    continue
                q = add(p,delta)
                if not (3<=q[0]<=WIDTH-3 and 27<=q[1]<=floor) or q in blocked:
                    continue
                extra = STEP + (17 if nd!=d else 0) + 12*used[segment(p,q)]
                if nd%2 not in axes.get(q,()) and axes.get(q):
                    extra += 10
                new_cost = cost+extra
                k=(q,nd)
                if new_cost >= best.get(k,float("inf")):
                    continue
                best[k],parents[k]=new_cost,state
                heapq.heappush(queue,(new_cost+estimate(q),next(salt),new_cost,k))
        if winner is None:
            raise ValueError(f'No connection for {spec["name"]}: {e}')
        trace=[]
        cur=winner
        while cur is not None:
            trace.append(cur)
            cur=parents[cur]
        trace.reverse()
        for (p,_),(q,d) in pairwise(trace):
            used[segment(p,q)] += 1
            axes.setdefault(q,set()).add(d%2)
        (sd,so),(ed,eo) = origins[trace[0]],ends[winner[0]]
        taken_ports[(e["a"],sd,so)] += 1
        taken_ports[(e["b"],ed,eo)] += 1
        points=[pin(src,sd,so),*[p for p,_ in trace],pin(dst,ed,eo)]
        paths.append((e,compress(points)))
    return nodes, paths


def intersects(a,b):
    return a[0]<b[2] and b[0]<a[2] and a[1]<b[3] and b[1]<a[3]


def place_labels(nodes, paths):
    obstacles=[bounds(n,1) for n in nodes.values()]
    answers={}
    for index,(edge,line) in enumerate(paths):
        label=edge.get("label")
        if not label:
            continue
        w=stringWidth(label,"Helvetica",7.1)+4
        for seg in sorted(pairwise(line),key=lambda s:-sum(abs(a-b) for a,b in zip(*s))):
            a,b=seg
            horizontal=a[1]==b[1]
            for frac in (.5,.32,.68):
                x=a[0]+frac*(b[0]-a[0])
                y=a[1]+frac*(b[1]-a[1])
                offsets=[(0,-6),(0,6)] if horizontal else [(w/2+2,0),(-w/2-2,0)]
                for dx,dy in offsets:
                    cx,cy=x+dx,y+dy
                    box=(cx-w/2,cy-4.3,cx+w/2,cy+4.3)
                    if box[0]<2 or box[2]>WIDTH-2 or box[1]<23 or any(intersects(box,r) for r in obstacles):
                        continue
                    if any(intersects(box,(min(p[0],q[0])-.6,min(p[1],q[1])-.6,max(p[0],q[0])+.6,max(p[1],q[1])+.6))
                           for _,other in paths for p,q in pairwise(other)):
                        continue
                    answers[index]=(cx,cy,label)
                    obstacles.append(box)
                    break
                if index in answers: break
            if index in answers: break
        if index not in answers:
            raise ValueError(f'Unplaced edge label {label} on {edge["a"]}{edge["b"]}')
    return answers


def render(spec,number):
    nodes,paths=route_edges(spec)
    labels=place_labels(nodes,paths)
    for stage,letter in enumerate("ABC",1):
        visible=[n for n in nodes.values() if n["stage"]<=stage]
        shown=[(i,e,points) for i,(e,points) in enumerate(paths)
               if max(nodes[e["a"]]["stage"],nodes[e["b"]]["stage"])<=stage]
        height=max([bounds(n)[3] for n in visible]+[p[1] for _,_,line in shown for p in line]
                   +[labels[i][1]+5 for i,_,_ in shown if i in labels])+7
        rules=spec.get("rule_rows", []) if letter=="C" else []
        if rules: height+=36+16*len(rules)
        stream=io.BytesIO()
        c=canvas.Canvas(stream,pagesize=(WIDTH,height))
        def color(v): return HexColor(v)
        def line(a,b):
            c.line(a[0],height-a[1],b[0],height-b[1])
        def polygon(points,fill=True):
            path=c.beginPath()
            path.moveTo(points[0][0],height-points[0][1])
            for x,y in points[1:]: path.lineTo(x,height-y)
            path.close()
            c.drawPath(path,stroke=1,fill=fill)
        c.setFillColor(color("#FFFFFF"))
        c.rect(0,0,WIDTH,height,fill=1,stroke=0)
        c.setFillColor(color(INK));c.setFont("Helvetica-Bold",12)
        c.drawString(8,height-14,spec["name"])
        c.setFillColor(color("#527074"));c.setFont("Helvetica-Bold",8)
        c.drawRightString(WIDTH-9,height-14,f'{number}{letter}')
        c.setStrokeColor(color("#CBD9D7"));c.setLineWidth(.65);line((8,20),(WIDTH-8,20))
        c.setLineJoin(1);c.setLineCap(1)
        for _,edge,points in shown:
            c.setStrokeColor(color(WIRE));c.setFillColor(color(WIRE));c.setLineWidth(.95)
            for a,b in pairwise(points):
                line(a,b)
            x,y=points[-1];px,py=points[-2]
            length=abs(x-px)+abs(y-py);dx=(x-px)/length;dy=(y-py)/length
            polygon([(x,y),(x-dx*5.1-dy*2,y-dy*5.1+dx*2),(x-dx*5.1+dy*2,y-dy*5.1-dx*2)])
        for n in visible:
            x,y=center(n);l,t,r,b=bounds(n);kind=n["kind"]
            fill,stroke=PAINT[kind];c.setStrokeColor(color(stroke));c.setFillColor(color(fill));c.setLineWidth(1.1)
            if kind=="gate":
                polygon([(l+6,t),(r-6,t),(r,t+6),(r,b-6),(r-6,b),(l+6,b),(l,b-6),(l,t+6)])
            elif kind=="actor":
                c.roundRect(l,height-b,r-l,b-t,6,stroke=1,fill=1)
            else:
                c.rect(l,height-b,r-l,b-t,stroke=1,fill=1)
                if kind=="record": line((l+2,b-3),(r-2,b-3))
            title_size=min(9.25,9.25*(r-l-8)/stringWidth(n["title"],"Helvetica-Bold",9.25))
            if title_size<7.25:raise ValueError(n["title"])
            lines=simpleSplit(n["detail"],"Helvetica",7.8,r-l-8)
            if len(lines)>2:raise ValueError(n["detail"])
            c.setFillColor(color(INK));c.setFont("Helvetica-Bold",title_size)
            baseline=y-(4 if len(lines)==2 else 1)
            c.drawCentredString(x,height-baseline,n["title"])
            c.setFont("Helvetica",7.8)
            for j,detail in enumerate(lines):c.drawCentredString(x,height-baseline-9-8*j,detail)
        for i,_,_ in shown:
            if i in labels:
                x,y,label=labels[i]
                c.setFont("Helvetica",7.1);c.setFillColor(color("#385457"));c.drawCentredString(x,height-y-2.4,label)
        if rules:
            yy=16*len(rules)+7
            c.setStrokeColor(color("#9BB6B3"));line((9,height-yy-12),(399,height-yy-12))
            c.setFillColor(color(INK));c.setFont("Helvetica-Bold",8.8);c.drawString(9,yy,"Shared invoice evidence");c.drawString(255,yy,"Disposition")
            for facts,decision in rules:
                yy-=16
                c.setFont("Helvetica",9.2);c.drawString(9,yy,facts);c.drawString(255,yy,decision)
        c.showPage();c.save()
        with pdfium.PdfDocument(stream.getvalue()) as doc:
            doc[0].render(scale=4).to_pil().save(OUTPUT/f"pattern-{number:02}{letter}.png",dpi=(288,288))


if __name__=="__main__":
    OUTPUT.mkdir(parents=True,exist_ok=True)
    for number,spec in enumerate(PATTERNS,1):
        render(spec,number)
